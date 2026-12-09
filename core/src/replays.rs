// Downloaded demos from the CS2 replays folder (game/csgo/replays) for match history.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

fn mtime(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Replay {
    pub path: String,
    pub size: u64,
    pub modified: u64,
    pub map: String,
}

// The map is in the demo header (first bytes, protobuf): look for "de_…", "cs_…", "ar_…".
// String length is the byte before it (the byte right after the string can look like a letter).
fn demo_map(p: &Path) -> String {
    use std::io::Read;
    let mut buf = vec![0u8; 4096];
    let n = fs::File::open(p).and_then(|mut f| f.read(&mut buf)).unwrap_or(0);
    let s = &buf[..n];
    for i in 1..s.len().saturating_sub(4) {
        if [b"de_", b"cs_", b"ar_"].iter().any(|pre| s[i..].starts_with(*pre)) {
            let len = s[i - 1] as usize;
            if (4..=48).contains(&len) && i + len <= s.len()
                && s[i..i + len].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                return String::from_utf8_lossy(&s[i..i + len]).into_owned();
            }
        }
    }
    String::new()
}

pub fn list_replays(cs2: String) -> Vec<Replay> {
    let Some(game) = Path::new(&cs2).ancestors().nth(3) else { return vec![] };
    let Ok(rd) = fs::read_dir(game.join("csgo").join("replays")) else { return vec![] };
    let mut v: Vec<Replay> = rd.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dem")))
        .map(|p| Replay {
            size: fs::metadata(&p).map_or(0, |m| m.len()),
            modified: mtime(&p),
            map: demo_map(&p),
            path: p.to_string_lossy().into_owned(),
        })
        .collect();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

pub fn open_replays(cs2: String) -> Result<(), String> {
    let dir = Path::new(&cs2).ancestors().nth(3).ok_or(t!("No CS2 path"))?.join("csgo").join("replays");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::process::Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}
