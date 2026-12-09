// Bodycam install for a new user: the CS2Cine project is copied from the app resources to the chosen drive,
// and everything we can't redistribute (map, hands and weapons, player models) is built from the user's own CS2.
// Unreal Engine 5.8 the user installs through the Epic Games Launcher, it can't be redistributed either.
// Finished stages and their versions go to <project>/clipforge_install.json: an interrupted install resumes
// where it stopped, and after an app update only what changed gets rebuilt.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

static CANCEL: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

// Stages in order with their versions; names and hints live in the UI.
// Bump a stage's version when it starts building something new (say, grenades and C4 in hands): users
// only rebuild that stage. A big new thing is better as its own stage, so it downloads without touching the rest.
// "copy": our project files (scripts, materials), refreshed automatically with every app version (sync_files).
// "rain": the "Cinema / after rain" style (copy of Dust2_HQ + CC0 Poly Haven textures), the render's default.
// "mirage": a second full map (level + its "after rain" copy), a separate stage so an update only downloads it.
// "shaders": a test render of a couple of frames that warms up shaders and checks everything works together.
const STAGES: &[(&str, u32)] = &[("copy", 1), ("blender", 1), ("map", 1), ("hands", 1), ("nades", 1), ("agents", 1), ("rain", 1), ("mirage", 1), ("shaders", 1)];
const STATE_FILE: &str = "clipforge_install.json";
const PROJECT: &str = "CS2Cine";
// roughly what the built project with model sources takes
const NEED_GB: f64 = 28.0;

fn project_dir(dir: &str) -> PathBuf {
    PathBuf::from(dir.trim()).join(PROJECT)
}

#[derive(Default)]
struct State {
    // app version our files were copied from
    app: String,
    // stage -> built version
    stages: std::collections::HashMap<String, u32>,
}

// None: no install here (or the project was built by hand, like on the dev machine)
fn read_state(proj: &Path) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(proj.join(STATE_FILE)).ok()?).ok()?;
    let mut st = State { app: v["app"].as_str().unwrap_or("").to_string(), ..Default::default() };
    if let Some(m) = v["stages"].as_object() {
        for (k, n) in m { st.stages.insert(k.clone(), n.as_u64().unwrap_or(0) as u32); }
    } else if let Some(a) = v["done"].as_array() {
        // old format, just a list of stages
        for k in a.iter().filter_map(|x| x.as_str()) { st.stages.insert(k.to_string(), 1); }
    }
    Some(st)
}

fn write_state(proj: &Path, st: &State) -> Result<(), String> {
    let v = serde_json::json!({ "app": st.app, "stages": st.stages });
    fs::write(proj.join(STATE_FILE), v.to_string()).map_err(|e| t!("couldn't write {file}: {e}", file = STATE_FILE, e))
}

// Stages that need (re)building: new ones aren't in the file, old ones have a lower version; files if the app updated
fn pending(st: &State, ver: &str) -> Vec<&'static str> {
    STAGES.iter().filter(|(k, need)| {
        let have = st.stages.get(*k).copied().unwrap_or(0);
        have < *need || (*k == "copy" && st.app != ver)
    }).map(|(k, _)| *k).collect()
}

// For bodycam_status: what of the CS2-built stuff is outdated in an installed project (our own files update themselves)
pub(crate) fn update_needed(ver: &str, proj: &Path) -> Vec<String> {
    let Some(st) = read_state(proj) else { return vec![] };
    if st.stages.is_empty() { return vec![]; }
    pending(&st, ver).into_iter().filter(|k| *k != "copy").map(String::from).collect()
}

// Before a render: the app updated, so drop fresh scripts and materials into the project (seconds, no questions)
pub(crate) fn sync_files(ver: &str, proj: &Path) -> Result<(), String> {
    let Some(mut st) = read_state(proj) else { return Ok(()) };
    if st.app == ver { return Ok(()); }
    let src = bundled_project().ok_or(t!("the app has no CS2Cine project - reinstall FragLight"))?;
    copy_project(&src, proj, |_, _| {})?;
    st.app = ver.to_string();
    st.stages.insert("copy".into(), STAGES[0].1);
    write_state(proj, &st)
}

#[derive(Debug, Clone, Serialize)]
pub struct Drive {
    pub root: String,
    pub free_gb: f64,
}

// Local drives with free space (removable and network ones aren't offered: the project is big and read constantly)
fn drives() -> Vec<Drive> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    (b'C'..=b'Z').filter_map(|d| {
        let root = format!("{}:\\", d as char);
        let wide: Vec<u16> = std::ffi::OsStr::new(&root).encode_wide().chain(Some(0)).collect();
        if unsafe { GetDriveTypeW(wide.as_ptr()) } != 3 { return None; }
        let free = crate::system::free_bytes(Path::new(&root))?;
        Some(Drive { root, free_gb: (free as f64 / 1e9 * 10.0).round() / 10.0 })
    }).collect()
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct InstallInfo {
    pub drives: Vec<Drive>,
    pub need_gb: f64,
    // stages already built in the chosen folder at the right version
    pub done: Vec<String>,
    // stages built earlier but at an old version: "Update" rebuilds them
    pub outdated: Vec<String>,
    // whether cs2.exe exists at the configured path: the map, hands and models come from its pak01
    pub cs2_ok: bool,
    pub running: bool,
}

/// Drives, finished stages in the chosen folder, whether CS2 is there (blocking)
pub fn info(dir: &str, cs2: &str, ver: &str) -> InstallInfo {
    {
        let st = (!dir.trim().is_empty()).then(|| read_state(&project_dir(&dir))).flatten().unwrap_or_default();
        let todo = pending(&st, ver);
        InstallInfo {
            drives: drives(),
            need_gb: NEED_GB,
            done: STAGES.iter().filter(|(k, _)| !todo.contains(k)).map(|(k, _)| k.to_string()).collect(),
            outdated: todo.iter().filter(|k| st.stages.contains_key(**k)).map(|k| k.to_string()).collect(),
            cs2_ok: !cs2.trim().is_empty() && Path::new(cs2.trim()).exists(),
            running: RUNNING.load(Ordering::SeqCst),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct InstallJob {
    // the folder CS2Cine will be created in (e.g. D:\clipforge)
    pub dir: String,
    pub engine: String,
    pub cs2: String,
}

// Project next to the installed app's exe (<exe>/ue/CS2Cine); from source, straight from the repo
fn bundled_project() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("ue").join(PROJECT)))
        .filter(|p| p.join("CS2Cine.uproject").exists())
        .or_else(|| Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("ue").join(PROJECT)).filter(|p| p.join("CS2Cine.uproject").exists()))
}

fn list_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() { list_files(&p, out)?; } else { out.push(p); }
    }
    Ok(())
}

fn copy_project(src: &Path, dst: &Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let mut files = vec![];
    list_files(src, &mut files).map_err(|e| t!("couldn't read the bundled project: {e}", e))?;
    let total = files.len() as u64;
    for (i, f) in files.iter().enumerate() {
        if CANCEL.load(Ordering::SeqCst) { return Err(t!("setup stopped").into()); }
        let rel = f.strip_prefix(src).map_err(|e| e.to_string())?;
        let to = dst.join(rel);
        if let Some(p) = to.parent() { fs::create_dir_all(p).map_err(|e| t!("couldn't create {path}: {e}", path = p.display(), e))?; }
        fs::copy(f, &to).map_err(|e| t!("couldn't copy {path}: {e}", path = rel.display(), e))?;
        progress(i as u64 + 1, total);
    }
    Ok(())
}

fn install(j: InstallJob, ver: &str, emit: &(dyn Fn(&'static str, u64, u64) + Sync)) -> Result<String, String> {
    if j.dir.trim().is_empty() { return Err(t!("no install folder selected").into()); }
    let proj = project_dir(&j.dir);
    let mut st = read_state(&proj).unwrap_or_default();
    if let Some(free) = crate::system::free_bytes(&proj) {
        if (free as f64 / 1e9) < NEED_GB && st.stages.is_empty() {
        return Err(t!("{free} GB free on the drive, ~{need} GB needed", free = format!("{:.1}", free as f64 / 1e9), need = format!("{NEED_GB:.0}")));
        }
    }
    // tools for the CS2 stages are fetched on first use (copying doesn't wait for them)
    let mut tools: Option<(PathBuf, PathBuf, PathBuf)> = None;
    for stage in pending(&st, ver) {
        if CANCEL.load(Ordering::SeqCst) { return Err(t!("setup stopped").into()); }
        emit(stage, 0, 0);
        if stage == "copy" {
            let src = bundled_project().ok_or(t!("the app has no CS2Cine project - reinstall FragLight"))?;
            copy_project(&src, &proj, |d, t| emit(stage, d, t))?;
        } else {
            if tools.is_none() {
                let engine = super::find_engine(&j.engine).ok_or(t!("Unreal Engine 5.8 not found: install it through the Epic Games Launcher"))?;
                let csgo = crate::s2v::csgo_dir(&j.cs2).ok_or(t!("CS2 not found: set cs2.exe in Settings"))?;
                let s2v = crate::s2v::ensure_cli()?;
                tools = Some((engine, csgo, s2v));
            }
            let (engine, csgo, s2v) = tools.clone().unwrap_or_default();
            let progress = |d: u64, t: u64| emit(stage, d, t);
            let c = super::stages::Ctx {
                proj: proj.clone(), tools: PathBuf::from(j.dir.trim()).join("tools"), csgo, engine, s2v,
                cancel: &CANCEL, progress: &progress,
            };
            match stage {
                "blender" => super::stages::blender(&c)?,
                "map" => super::stages::map(&c, "de_dust2", "Dust2")?,
                "mirage" => super::stages::extra_map(&c, "de_mirage", "Mirage")?,
                "hands" => super::stages::viewmodels(&c, false)?,
                "nades" => super::stages::viewmodels(&c, true)?,
                "agents" => super::stages::agents(&c)?,
                "rain" => super::stages::rain(&c)?,
                "shaders" => super::stages::shaders(&c)?,
        _ => return Err(t!("unknown stage \"{stage}\"", stage)),
            }
        }
        let need = STAGES.iter().find(|(k, _)| *k == stage).map_or(1, |s| s.1);
        st.stages.insert(stage.to_string(), need);
        if stage == "copy" { st.app = ver.to_string(); }
        write_state(&proj, &st)?;
    }
    emit("done", 1, 1);
    Ok(proj.join("CS2Cine.uproject").display().to_string())
}

/// Install (blocking, up to an hour): returns the path to CS2Cine.uproject, which the app keeps as the bodycam project.
/// emit(stage, done, total) reports progress; ver is the app version
pub fn run(job: InstallJob, ver: &str, emit: &(dyn Fn(&'static str, u64, u64) + Sync)) -> Result<String, String> {
    if RUNNING.swap(true, Ordering::SeqCst) { return Err(t!("bodycam setup is already running").into()); }
    CANCEL.store(false, Ordering::SeqCst);
    let res = install(job, ver, emit);
    RUNNING.store(false, Ordering::SeqCst);
    res
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

// Epic launcher (Unreal Engine tab) or its download page
pub fn open(url: &str) -> Result<(), String> {
    if !(url.starts_with("com.epicgames.launcher://") || url.starts_with("https://store.epicgames.com/")) {
        return Err(t!("unknown link").into());
    }
    Command::new("explorer").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}
