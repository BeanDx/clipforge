// Demo archive: the .dem files that were opened or added. The files on disk are never touched.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub map: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub match_sec: Option<u64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub score: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Demo {
    pub path: String,
    pub file: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub size: u64,
    /// highlights in the demo; None if it hasn't been parsed yet
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clips: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<Info>,
    #[serde(default)]
    pub added_at: u64,
    #[serde(default)]
    pub opened_at: u64,
}

impl Demo {
    pub fn map(&self) -> &str {
        self.info.as_ref().map_or("", |i| i.map.as_str())
    }
    pub fn name(&self) -> &str {
        if self.title.is_empty() { &self.file } else { &self.title }
    }
}

fn file() -> PathBuf {
    crate::util::data_dir().join("archive.json")
}

/// The archive; without our own file it's imported from the previous version
pub fn load() -> Vec<Demo> {
    if let Ok(raw) = fs::read(file()) {
        return serde_json::from_slice(&raw).unwrap_or_default();
    }
    let mut list: Vec<Demo> = crate::settings::legacy("cf-demos").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    for d in &mut list {
        if d.map().is_empty() {
            let map = crate::settings::legacy(&format!("cf-info:{}", d.path))
                .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v| v["map"].as_str().map(str::to_string))
                .unwrap_or_default();
            if !map.is_empty() {
                d.info.get_or_insert_with(Info::default).map = map;
            }
        }
        if d.opened_at == 0 {
            d.opened_at = d.added_at;
        }
    }
    let _ = save(&list);
    list
}

pub fn save(list: &[Demo]) -> Result<(), String> {
    let p = file();
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let json = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// Map from the demo header: a length-prefixed de_xxx name in the first 4 KB
pub fn demo_map(p: &Path) -> String {
    use std::io::Read;
    let mut buf = vec![0u8; 4096];
    let n = fs::File::open(p).and_then(|mut f| f.read(&mut buf)).unwrap_or(0);
    let s = &buf[..n];
    for i in 1..s.len().saturating_sub(4) {
        if [b"de_", b"cs_", b"ar_"].iter().any(|pre| s[i..].starts_with(*pre)) {
            let len = s[i - 1] as usize;
            if (4..=48).contains(&len) && i + len <= s.len() && s[i..i + len].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                return String::from_utf8_lossy(&s[i..i + len]).into_owned();
            }
        }
    }
    String::new()
}

/// Demo opened: moves to the top with size, moment count and open time
pub fn opened(list: &mut Vec<Demo>, path: &str, size: u64, clips: u32) {
    let now = crate::util::now_ms();
    let prev = list.iter().position(|d| d.path.eq_ignore_ascii_case(path)).map(|i| list.remove(i));
    let file = Path::new(path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let d = match prev {
        Some(mut d) => {
            d.size = size;
            d.clips = Some(clips);
            d.opened_at = now;
            d
        }
        None => Demo { path: path.to_string(), file, title: String::new(), size, clips: Some(clips), info: None, added_at: now, opened_at: now },
    };
    list.insert(0, d);
}

pub fn set_info(list: &mut [Demo], path: &str, info: Info) {
    if let Some(d) = list.iter_mut().find(|d| d.path.eq_ignore_ascii_case(path)) {
        d.info = Some(info);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Added {
    pub list: Vec<Demo>,
    pub added: usize,
    pub bad: Vec<String>,
}

/// Adds demos to the top of the archive. Known ones move up keeping their title and data.
pub fn add(mut list: Vec<Demo>, paths: Vec<String>) -> Added {
    let mut seen = HashSet::new();
    let mut fresh = Vec::new();
    let mut bad = Vec::new();
    for path in paths {
        if !path.to_lowercase().ends_with(".dem") || !seen.insert(path.to_lowercase()) {
            continue;
        }
        let p = Path::new(&path);
        let file = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        let size = match fs::metadata(p) {
            Ok(m) if m.is_file() => m.len(),
            _ => {
            bad.push(t!("{file}: file not found", file));
                continue;
            }
        };
        let now = crate::util::now_ms();
        let prev = list.iter().position(|d| d.path.eq_ignore_ascii_case(&path)).map(|i| list.remove(i));
        let d = match prev {
            Some(mut d) => {
                d.size = size;
                d.file = file;
                if d.map().is_empty() {
                    let map = demo_map(p);
                    if !map.is_empty() {
                        d.info.get_or_insert_with(Info::default).map = map;
                    }
                }
                d
            }
            None => {
                let map = demo_map(p);
                Demo {
                    path: path.clone(),
                    file,
                    title: String::new(),
                    size,
                    clips: None,
                    info: (!map.is_empty()).then(|| Info { map, ..Info::default() }),
                    added_at: now,
                    opened_at: now,
                }
            }
        };
        fresh.push(d);
    }
    let added = fresh.len();
    fresh.extend(list);
    Added { list: fresh, added, bad }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_entries_parse() {
        let raw = r#"[{"path":"C:/a.dem","file":"a.dem","title":"","size":5,"clips":43,"info":{"map":"de_dust2","source":"Valve MM","matchSec":2110,"score":"13:10"},"addedAt":1,"openedAt":2},
                     {"path":"C:/b.dem","file":"b.dem","title":"x","size":7,"clips":0,"addedAt":3}]"#;
        let l: Vec<Demo> = serde_json::from_str(raw).unwrap();
        assert_eq!(l[0].map(), "de_dust2");
        assert_eq!(l[0].info.as_ref().unwrap().match_sec, Some(2110));
        assert_eq!(l[1].name(), "x");
        assert_eq!(l[1].opened_at, 0);
    }

    #[test]
    fn add_puts_new_first_and_keeps_old() {
        let dir = std::env::temp_dir().join(format!("cf-arc-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.dem");
        let mut head = vec![0u8; 64];
        head.extend_from_slice(&[8]);
        head.extend_from_slice(b"de_nuke1");
        fs::write(&a, &head).unwrap();
        let old = Demo { path: dir.join("old.dem").to_string_lossy().into(), file: "old.dem".into(), title: "mine".into(), size: 1, clips: Some(3), info: None, added_at: 1, opened_at: 1 };
        let r = add(vec![old.clone()], vec![a.to_string_lossy().into(), a.to_string_lossy().into(), dir.join("nope.dem").to_string_lossy().into(), "x.txt".into()]);
        assert_eq!(r.added, 1);
        assert_eq!(r.bad.len(), 1);
        assert_eq!(r.list[0].map(), "de_nuke1");
        assert_eq!(r.list[1].title, "mine");
        let r2 = add(r.list, vec![old.path.clone()]);
        assert_eq!(r2.bad.len(), 1); // old.dem is gone, so it stays in place
        assert_eq!(r2.list.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }
}
