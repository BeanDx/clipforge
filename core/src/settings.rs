// App settings live in settings.json in the data dir. On first run they're imported from the previous
// version; all of its cf-* keys are also kept as-is in tauri-storage.json for screens that still read them.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Paths {
    pub hlae: String,
    pub cs2: String,
    pub out: String, // where highlights are saved
}

// Video format every new clip starts with
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct VideoDefault {
    pub aspect: String,
    #[serde(rename = "resId")]
    pub res_id: String,
    pub stretch: bool, // stretch 4:3 to 16:9
}

impl Default for VideoDefault {
    fn default() -> Self {
        VideoDefault { aspect: "16:9".into(), res_id: "1920x1080".into(), stretch: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub paths: Paths,
    // MM / Premier lobby read from CS2 memory. Experimental and a VAC risk, so opt-in only.
    pub lobby_mem: bool,
    pub faceit_key: String,
    pub start_key: String,
    pub video_default: VideoDefault,
    // already imported from the previous version (or there was none), don't import again
    pub migrated: bool,
    // "auto" follows the Windows UI language, otherwise "en" / "ru"
    pub lang: String,
    // how the UI window is drawn: "auto", "vulkan", "dx12", "gl" or "cpu"; applies on the next start
    pub gpu: String,
    // the first-run setup wizard was finished or skipped; settings saved before it existed count as done
    #[serde(default = "yes")]
    pub setup_done: bool,
}

fn yes() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            paths: Paths::default(),
            lobby_mem: false,
            faceit_key: String::new(),
            start_key: "f10".into(),
            video_default: VideoDefault::default(),
            migrated: false,
            lang: "auto".into(),
            gpu: "auto".into(),
            setup_done: false,
        }
    }
}

// Aspect ratios and resolutions: id, aspect, label, width, height
pub const RATIOS: [&str; 4] = ["16:9", "4:3", "1:1", "9:16"];
pub const RESOLUTIONS: [(&str, &str, &str, u32, u32); 11] = [
    ("1280x720", "16:9", "720p", 1280, 720),
    ("1920x1080", "16:9", "1080p", 1920, 1080),
    ("2560x1440", "16:9", "1440p", 2560, 1440),
    ("3840x2160", "16:9", "4K", 3840, 2160),
    ("960x720", "4:3", "720p", 960, 720),
    ("1280x960", "4:3", "960p", 1280, 960),
    // stretched 4:3 for Full HD: exactly 1920×1080 after stretching
    ("1440x1080", "4:3", "1080p", 1440, 1080),
    ("1600x1200", "4:3", "1200p", 1600, 1200),
    ("1080x1080", "1:1", "1080p", 1080, 1080),
    ("1080x1920", "9:16", "1080p", 1080, 1920),
    ("720x1280", "9:16", "720p", 720, 1280),
];
pub const START_KEYS: [(&str, &str); 11] = [
    ("f10", "F10"),
    ("f9", "F9"),
    ("f8", "F8"),
    ("f7", "F7"),
    ("f6", "F6"),
    ("f11", "F11"),
    ("ins", "Insert"),
    ("home", "Home"),
    ("end", "End"),
    ("pgup", "Page Up"),
    ("pgdn", "Page Down"),
];

fn file() -> PathBuf {
    crate::util::data_dir().join("settings.json")
}

pub fn default_paths() -> Paths {
    let own = crate::util::data_dir().join("hlae").join("HLAE.exe");
    let hlae = if own.is_file() { own.to_string_lossy().into_owned() } else { r"C:\Program Files (x86)\HLAE\HLAE.exe".into() };
    let cs2 = crate::steam::find_cs2()
        .unwrap_or_else(|| r"C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe".into());
    let videos = crate::steam::reg(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Shell Folders", "My Video")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Videos")))
        .unwrap_or_else(std::env::temp_dir);
    Paths { hlae, cs2, out: videos.join("clipforge").to_string_lossy().into_owned() }
}

pub fn load() -> Settings {
    let mut s: Settings = fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    crate::i18n::set(crate::i18n::resolve(&s.lang));
    let mut changed = false;
    if !s.migrated {
        if let Some(raw) = crate::legacy::old_storage() {
            import(&mut s, &raw);
            // came from the previous version: already set up there
            s.setup_done = true;
            let _ = fs::create_dir_all(crate::util::data_dir());
            if let Ok(json) = serde_json::to_vec_pretty(&raw) {
                let _ = fs::write(crate::util::data_dir().join("tauri-storage.json"), json);
            }
        }
        s.migrated = true;
        changed = true;
    }
    let d = default_paths();
    for (v, def) in [(&mut s.paths.hlae, d.hlae), (&mut s.paths.cs2, d.cs2), (&mut s.paths.out, d.out)] {
        if v.trim().is_empty() {
            *v = def;
            changed = true;
        }
    }
    if changed {
        let _ = save(&s);
    }
    s
}

fn import(s: &mut Settings, raw: &BTreeMap<String, String>) {
    if let Some(p) = raw.get("cf-paths").and_then(|v| serde_json::from_str::<Paths>(v).ok()) {
        s.paths = p;
    }
    if let Some(k) = raw.get("cf-faceit-key") {
        s.faceit_key = k.trim().to_string();
    }
    if let Some(v) = raw.get("cf-lobby-mem") {
        s.lobby_mem = v == "1";
    }
    if let Some(k) = raw.get("cf-start-key").filter(|k| START_KEYS.iter().any(|(id, _)| id == k)) {
        s.start_key = k.clone();
    }
    if let Some(v) = raw.get("cf-video-default").and_then(|v| serde_json::from_str::<VideoDefault>(v).ok()) {
        s.video_default = v;
    }
}

/// A key from the imported old settings, for screens that still read them
pub fn legacy(key: &str) -> Option<String> {
    let raw: BTreeMap<String, String> = serde_json::from_slice(&fs::read(crate::util::data_dir().join("tauri-storage.json")).ok()?).ok()?;
    raw.get(key).cloned()
}

pub fn save(s: &Settings) -> Result<(), String> {
    let p = file();
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let json = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    // write to a temp file first so a crash can't corrupt the old settings
    let tmp = p.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

pub fn exists(p: &str) -> bool {
    !p.trim().is_empty() && Path::new(p.trim()).is_file()
}
