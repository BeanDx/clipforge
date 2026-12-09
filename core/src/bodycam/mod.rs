// Bodycam: a demo segment rendered in Unreal Engine 5 to look like body camera footage.
// The CS2Cine project builds the scene (Scripts/scene.py: map, lights, CS2 hands and weapons, enemies,
// smokes, tracers), Movie Render Queue writes frames, ffmpeg assembles the video with a timestamp.
// Order: scripts/bodycam.cjs (demo data) → UnrealEditor-Cmd + scene.py (scene and sequence)
// → UnrealEditor-Cmd -game with MRQ (PNG frames) → ffmpeg (Scripts/comp_bodycam.txt) → mp4 in the clips folder.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use crate::util::no_window;

pub mod install;
pub mod stages;

pub(crate) static CANCEL: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

// Maps the project has a level for (/Game/Maps/<name>). The rest come later
pub const MAPS: &[(&str, &str)] = &[("de_dust2", "Dust2"), ("de_mirage", "Mirage")];
    // level for the "Cinema / after rain" style: a copy of the map level with CC0 terrain and wet ground
pub(crate) fn rain_level(lvl: &str) -> String {
    format!("{lvl}_HQ")
}
const ENGINE_VER: &str = "5.8";
const FPS: i64 = 30;
const TICKRATE: f64 = 64.0;

pub fn cmd_exe(engine: &Path) -> PathBuf {
    engine.join("Engine").join("Binaries").join("Win64").join("UnrealEditor-Cmd.exe")
}

// Engine folders from the registry (Epic launcher and source builds) and the usual places on disks
fn engine_candidates() -> Vec<PathBuf> {
    let mut out = vec![];
    for (key, val) in [
        (r"HKCU\SOFTWARE\Epic Games\Unreal Engine\Builds", None),
        (r"HKLM\SOFTWARE\EpicGames\Unreal Engine", Some("InstalledDirectory")),
    ] {
        let mut cmd = Command::new("reg");
        cmd.args(["query", key, "/s"]);
        if let Some(v) = val { cmd.args(["/v", v]); }
        no_window(&mut cmd);
        if let Ok(o) = cmd.output() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some(i) = line.find("REG_SZ") {
                    let p = line[i + 6..].trim();
                    if !p.is_empty() { out.push(PathBuf::from(p)); }
                }
            }
        }
    }
    for d in b'C'..=b'Z' {
        let d = d as char;
        for p in [format!(r"{d}:\UE5\UE_{ENGINE_VER}"), format!(r"{d}:\Program Files\Epic Games\UE_{ENGINE_VER}"), format!(r"{d}:\Epic Games\UE_{ENGINE_VER}")] {
            out.push(PathBuf::from(p));
        }
    }
    out
}

// Engine version: Engine/Build/Build.version (MajorVersion.MinorVersion)
fn engine_version(engine: &Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(engine.join("Engine").join("Build").join("Build.version")).ok()?).ok()?;
    Some(format!("{}.{}", v["MajorVersion"].as_u64()?, v["MinorVersion"].as_u64()?))
}

pub fn find_engine(hint: &str) -> Option<PathBuf> {
    let hint = hint.trim();
    if !hint.is_empty() {
    // UnrealEditor.exe itself works too: walk up to the engine root
        let p = PathBuf::from(hint);
        return p.ancestors().find(|a| cmd_exe(a).exists()).map(Path::to_path_buf);
    }
    let all = engine_candidates();
    let ok: Vec<_> = all.into_iter().filter(|p| cmd_exe(p).exists()).collect();
    ok.iter().find(|p| engine_version(p).as_deref() == Some(ENGINE_VER)).or(ok.first()).cloned()
}

fn find_project(hint: &str) -> Option<PathBuf> {
    let hint = hint.trim();
    let check = |p: PathBuf| -> Option<PathBuf> {
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("uproject")) { return p.exists().then_some(p); }
        let f = p.join("CS2Cine.uproject");
        f.exists().then_some(f)
    };
    if !hint.is_empty() { return check(PathBuf::from(hint)); }
    let docs = std::env::var("USERPROFILE").map(|h| PathBuf::from(h).join("Documents").join("Unreal Projects").join("CS2Cine")).ok();
    docs.into_iter()
        .chain((b'C'..=b'Z').map(|d| PathBuf::from(format!(r"{}:\UE5\Projects\CS2Cine", d as char))))
        .find_map(check)
}

fn local_clipforge() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("clipforge")
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Status {
    pub engine: Option<String>,
    pub engine_ver: Option<String>,
    pub need_ver: &'static str,
    pub project: Option<String>,
    // Scripts/scene.py, look_bodycam.env, comp_bodycam.txt
    pub scripts: bool,
    // CS2 hands: viewmodels of all guns and the knife with animations (Content/VM_vm_* + clips in %LOCALAPPDATA%\clipforge\viewmodel)
    pub vm: bool,
    // enemy models with animations (agent_t in %LOCALAPPDATA%\clipforge\agent)
    pub agents: bool,
    // demo maps the project has a level for
    pub maps: Vec<String>,
    pub editor_open: bool,
    pub gpu: Option<String>,
    pub vram_gb: Option<f64>,
    // total RAM, GB: UE itself takes ~9.5 while rendering
    pub ram_gb: Option<f64>,
    // free space on the drive frames are written to
    pub free_gb: Option<f64>,
    pub ffmpeg: bool,
    pub running: bool,
    // installed project where some CS2-built stages are outdated (new stage version): offer "Update"
    pub update: Vec<String>,
    // the folder the install went into (CS2Cine's parent)
    pub install_dir: Option<String>,
    // maps with the "Cinema / after rain" style (a <level>_HQ copy with CC0 terrain and wet ground + look_rain.env)
    pub rain_maps: Vec<String>,
}

/// What's installed and what to render with (blocking: registry, drives, GPU)
pub fn status(engine: &str, project: &str, hlae: &str, ver: &str) -> Status {
    {
        let eng = find_engine(engine);
        let proj = find_project(project);
        let pdir = proj.as_ref().and_then(|p| p.parent().map(Path::to_path_buf));
        let jobs = jobs_dir(pdir.as_deref());
        let has = |rel: &str| pdir.as_ref().is_some_and(|d| d.join(rel).exists());
        let maps = MAPS.iter()
            .filter(|(_, lvl)| has(&format!("Content/Maps/{lvl}.umap")))
            .map(|(m, _)| m.to_string()).collect();
        let gpu = crate::rec::preflight::main_gpu();
        Status {
            engine_ver: eng.as_deref().and_then(engine_version),
            engine: eng.map(|p| p.display().to_string()),
            need_ver: ENGINE_VER,
            project: proj.as_ref().map(|p| p.display().to_string()),
            scripts: ["Scripts/scene.py", "Scripts/look_bodycam.env", "Scripts/comp_bodycam.txt"].iter().all(|f| has(f)),
            vm: (has("Content/VM_vm_ak47/vm_ak47_Anim.uasset") && (has("Saved/clips/viewmodel/vm_ak47_clips.json") || local_clipforge().join("viewmodel").join("vm_ak47_clips.json").exists()))
                || (has("Content/ViewmodelFBX/vm_ak47_Anim.uasset") && local_clipforge().join("viewmodel").join("vm_clips.json").exists()),
            agents: has("Saved/clips/agent/agent_t_clips.json") || local_clipforge().join("agent").join("agent_t_clips.json").exists(),
            maps,
            editor_open: crate::util::process_running("UnrealEditor.exe"),
            gpu: gpu.as_ref().map(|g| g.0.clone()),
            vram_gb: gpu.map(|g| (g.1 * 10.0).round() / 10.0),
            ram_gb: total_ram_gb(),
            free_gb: crate::system::free_bytes(&jobs).map(|b| (b as f64 / 1e9 * 10.0).round() / 10.0),
            ffmpeg: crate::ffmpeg::find(hlae).is_some(),
            running: RUNNING.load(Ordering::SeqCst),
            update: pdir.as_deref().map(|d| install::update_needed(ver, d)).unwrap_or_default(),
            install_dir: pdir.as_deref().and_then(Path::parent).map(|d| d.display().to_string()),
            rain_maps: MAPS.iter()
                .filter(|(_, lvl)| has(&format!("Content/Maps/{}.umap", rain_level(lvl))) && has("Scripts/look_rain.env"))
                .map(|(m, _)| m.to_string()).collect(),
        }
    }
}

fn total_ram_gb() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then(|| (m.ullTotalPhys as f64 / 1073741824.0 * 10.0).round() / 10.0)
}

// Job folder lives on the project drive (final frames weigh up to ~10 GB, the system drive stays alone)
fn jobs_dir(project_dir: Option<&Path>) -> PathBuf {
    match project_dir {
        Some(d) => d.join("Saved").join("clipforge_jobs"),
        None => local_clipforge().join("bodycam"),
    }
}

// Frames of jobs that crashed or were stopped: gigabytes of PNGs nobody needs anymore
fn clean_old_frames(jobs: &Path) {
    let Ok(it) = fs::read_dir(jobs) else { return };
    for e in it.filter_map(Result::ok) {
        let f = e.path().join("frames");
        if f.is_dir() { let _ = fs::remove_dir_all(&f); }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Job {
    demo: String,
    steamid: String,
    start: i64,
    end: i64,
    engine: String,
    project: String,
    hlae: String,
    // cs2.exe: gunshot sounds come from its pak01
    cs2: String,
    out: String,
    // draft: 1080p and 2 samples (quick look); final: as in look_bodycam.env
    quality: String,
    shake: f64,
    tracers: bool,
    smoke: bool,
    // grenades (flight, explosions, fire) and the bomb on site
    #[serde(default = "yes")]
    nades: bool,
    // look: "bodycam" (as in game) or "rain" ("Cinema / after rain")
    #[serde(default)]
    style: String,
}

fn yes() -> bool { true }

/// Render progress: stage and how much is done; a warning doesn't stop the render
#[derive(Debug, Clone)]
pub enum Ev {
    Progress(&'static str, u64, u64),
    Warning(String),
}

// Look variables from look_bodycam.env: lines like `export A=1 B="2,3"`
pub(crate) fn read_env(file: &Path) -> Vec<(String, String)> {
    let Ok(text) = fs::read_to_string(file) else { return vec![] };
    let mut out = vec![];
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some(rest) = line.strip_prefix("export ") else { continue };
        for kv in rest.split_whitespace() {
            if let Some((k, v)) = kv.split_once('=') {
                out.push((k.to_string(), v.trim_matches('"').trim_matches('\'').to_string()));
            }
        }
    }
    out
}

fn count_png(dir: &Path) -> u64 {
    fs::read_dir(dir).map(|it| it.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "png")).count() as u64).unwrap_or(0)
}

// Runs UnrealEditor-Cmd; waits for the end, watches for cancel, calls tick once a second
fn run_ue(mut cmd: Command, log: &Path, mut tick: impl FnMut()) -> Result<(), String> {
    let f = fs::File::create(log).map_err(|e| e.to_string())?;
    cmd.stdout(Stdio::from(f.try_clone().map_err(|e| e.to_string())?)).stderr(Stdio::from(f));
    no_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| t!("couldn't start Unreal Engine: {e}", e))?;
    loop {
        if CANCEL.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(t!("render stopped").into());
        }
        match child.try_wait() {
            Ok(Some(_)) => return Ok(()),
            Ok(None) => { tick(); std::thread::sleep(Duration::from_millis(1000)); }
            Err(e) => return Err(e.to_string()),
        }
    }
}

// Last errors from the UE log, so the message says where it tripped
pub(crate) fn log_errors(log: &Path) -> String {
    let text = fs::read(log).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    let errs: Vec<&str> = text.lines()
        .filter(|l| l.contains("LogPython: Error") || l.contains("Traceback") || l.contains("Error:") && l.contains("Python"))
        .collect();
    let tail = errs.iter().rev().take(3).rev().map(|l| l.chars().take(220).collect::<String>()).collect::<Vec<_>>().join(" | ");
    if tail.is_empty() { t!("details in {log}", log = log.display()) } else { tail }
}

// MRQ PNGs sometimes have junk after IEND or are truncated: cut the tail, replace a truncated frame with its neighbor.
// Frames are 5–10 MB and there are a thousand of them, so read only the start and the last 64 KB and truncate in place.
fn png_end(p: &Path) -> Option<u64> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    let mut head = [0u8; 8];
    f.read_exact(&mut head).ok()?;
    if &head != b"\x89PNG\r\n\x1a\n" || len < 4096 { return None; }
    let from = len.saturating_sub(64 * 1024);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut tail = vec![];
    f.read_to_end(&mut tail).ok()?;
    let i = tail.windows(4).position(|w| w == b"IEND")?;
    let end = from + i as u64 + 8;
    (end <= len).then_some(end)
}

fn fix_frames(dir: &Path, first: i64, last: i64, mut progress: impl FnMut(u64)) -> u32 {
    let mut fixed = 0;
    let mut prev: Option<PathBuf> = None;
    for f in first..=last {
        let p = dir.join(format!("f_{f:04}.png"));
        match png_end(&p) {
            Some(end) => {
                if fs::metadata(&p).is_ok_and(|m| m.len() > end) {
                    if let Ok(file) = fs::OpenOptions::new().write(true).open(&p) { let _ = file.set_len(end); }
                }
                prev = Some(p);
            }
            None => {
                if let Some(src) = &prev { let _ = fs::copy(src, &p); }
                fixed += 1;
            }
        }
        if (f - first) % 20 == 0 { progress((f - first) as u64); }
    }
    fixed
}

// Weapon, grenade and bomb sounds from the installed CS2 (sounds/weapons/..., WAV), exported once and again
// after game updates, into the bodycam project folder (not the system drive)
fn ensure_sounds(cs2: &str, pdir: &Path, ffmpeg: &Path) -> Result<PathBuf, String> {
    let _busy = crate::s2v::BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let csgo = crate::s2v::csgo_dir(cs2).ok_or(t!("CS2 folder not found - set cs2.exe in settings"))?;
    let pak = csgo.join("pak01_dir.vpk");
    let meta = fs::metadata(&pak).map_err(|_| t!("pak01_dir.vpk not found in the CS2 folder").to_string())?;
    let list = crate::node::run("bodycam_audio.cjs", &["--list"])?;
    let stamp = format!("{}|{}|{:?}|{}", crate::s2v::S2V_VERSION, meta.len(), meta.modified().ok(), list.len());
    // sounds used to live in %LOCALAPPDATA%\clipforge\sounds; that's our cache, clear it off drive C
    let _ = fs::remove_dir_all(local_clipforge().join("sounds"));
    let out = pdir.join("Saved").join("clipforge_sounds");
    let stamp_file = out.join("stamp.txt");
    if fs::read_to_string(&stamp_file).ok().as_deref() == Some(stamp.as_str()) { return Ok(out); }
    let exe = crate::s2v::ensure_cli()?;
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut cmd = Command::new(&exe);
    cmd.arg("-i").arg(&pak).arg("-f").arg(list.trim()).arg("-d").arg("-o").arg(&out);
    no_window(&mut cmd);
    cmd.output().map_err(|e| t!("could not start Source 2 Viewer: {e}", e))?;
    if !out.join("sounds").join("weapons").join("ak47").join("ak47_01.wav").exists() {
        return Err(t!("couldn't export weapon sounds from CS2").into());
    }
    // some CS2 sounds are mp3, the mixer only reads WAV
    let mut files = vec![];
    let _ = list_all(&out, &mut files);
    for mp3 in files.iter().filter(|f| f.extension().is_some_and(|e| e == "mp3")) {
        let mut c = Command::new(ffmpeg);
        c.args(["-loglevel", "error", "-y", "-i"]).arg(mp3).args(["-ar", "44100", "-ac", "2", "-c:a", "pcm_s16le"]).arg(mp3.with_extension("wav"));
        no_window(&mut c);
        let _ = c.output();
    }
    let _ = fs::write(&stamp_file, &stamp);
    Ok(out)
}

fn list_all(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() { list_all(&p, out)?; } else { out.push(p); }
    }
    Ok(())
}

// Timestamp filter: the time on the badge starts at the current moment
fn comp_filter(file: &Path) -> Result<String, String> {
    let text = fs::read_to_string(file).map_err(|e| t!("missing {file}: {e}", file = file.display(), e))?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("gmtime\\:") {
        let (a, b) = rest.split_at(i + 8);
        out.push_str(a);
        let digits = b.chars().take_while(char::is_ascii_digit).count();
        out.push_str(&now.to_string());
        rest = &b[digits..];
    }
    out.push_str(rest);
    Ok(out.lines().map(str::trim).collect::<Vec<_>>().join(""))
}

// Flashbang: the player got blinded (data/blind.json: [tick, seconds]). The whole frame goes white and fades by
// the end of the blind, like CS2: ~40% of the time solid white, then smooth. The white layer is computed at 32x18 and scaled up, so it's cheap.
// Inserted after downscaling to 1920x1080, before the crosshair and timestamp (so the camera badge isn't blown out).
fn add_blind(filter: &mut String, blind_json: &Path, start: i64, first: i64) {
    let Ok(text) = fs::read_to_string(blind_json) else { return };
    let ev: Vec<(i64, f64)> = serde_json::from_str(&text).unwrap_or_default();
    let t0 = first as f64 / FPS as f64;
    let terms: Vec<String> = ev.iter().filter(|e| e.1 > 0.1).map(|&(t, d)| {
        let a = (t - start) as f64 / TICKRATE - t0;
        let b = a + d.min(5.5);
        format!("between(T,{a:.3},{b:.3})*min(1,({b:.3}-T)/{:.3})", (b - a) * 0.6)
    }).collect();
    if terms.is_empty() { return; }
    let Some(i) = filter.find("format=yuv420p") else { return };
    let head = filter[..i].trim_end_matches(',').to_string();
    let rest = filter[i..].to_string();
    *filter = format!(
        "{head}[blb];color=white:s=32x18:r={FPS},format=yuva444p,geq=lum=235:cb=128:cr=128:a='255*min(1,{})',scale=1920:1080[blw];[blb][blw]overlay=shortest=1,{rest}",
        terms.join("+"));
}

// Sniper scope: on the segments from data/scope.json (ticks where the player is scoped with AWP/SSG/SCAR/G3SG1)
// a black mask with a round window and thin crosshair goes over the frame, like CS2. The zoom itself is the UE camera.
// The mask is computed once (1920x1080 frame) and looped; inserted before the timestamp badge.
fn add_scope(filter: &mut String, scope_json: &Path, start: i64, first: i64) {
    let Ok(text) = fs::read_to_string(scope_json) else { return };
    let ranges: Vec<(i64, i64)> = serde_json::from_str(&text).unwrap_or_default();
    let t0 = first as f64 / FPS as f64;
    let enable: Vec<String> = ranges.iter()
        .map(|&(a, b)| format!("between(t,{:.3},{:.3})", (a - start) as f64 / TICKRATE - t0 - 0.5 / FPS as f64, (b - start) as f64 / TICKRATE - t0 + 0.5 / FPS as f64))
        .collect();
    let Some(i) = filter.find("format=yuv420p,") else { return };
    if enable.is_empty() { return; }
    // window radius is 0.46 of the height with a 3 px soft edge, slightly darker toward the edge; 2 px crosshair
    let mask = format!(
        "color=black:s=1920x1080:r={FPS}:d=1,format=yuva444p,\
         geq=lum=0:cb=128:cr=128:a='255*min(1,max(max(clip((hypot(X-960,Y-540)-497)/3,0,1),0.45*pow(hypot(X-960,Y-540)/497,6)),lte(abs(X-959.5),1)+lte(abs(Y-539.5),1)))',\
         loop=-1:1[scm]");
    let at = i + "format=yuv420p".len();
    let tail = filter[at + 1..].to_string();
    filter.truncate(at);
    filter.push_str(&format!("[scb];{mask};[scb][scm]overlay=shortest=1:enable='{}',{tail}", enable.join("+")));
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// Renders a moment in Unreal Engine (blocking, minutes) and returns the mp4 path. ver is the app version
/// (an installed project gets fresh scripts if it changed)
pub fn render(j: Job, ver: &str, on: &(dyn Fn(Ev) + Sync)) -> Result<String, String> {
    if RUNNING.swap(true, Ordering::SeqCst) { return Err(t!("an Unreal Engine render is already running").into()); }
    CANCEL.store(false, Ordering::SeqCst);
    let res = run(j, ver, on);
    RUNNING.store(false, Ordering::SeqCst);
    res
}

fn run(j: Job, ver: &str, on: &(dyn Fn(Ev) + Sync)) -> Result<String, String> {
    let emit = |stage: &'static str, done: u64, total: u64| on(Ev::Progress(stage, done, total));
    let engine = find_engine(&j.engine).ok_or(t!("Unreal Engine 5.8 not found"))?;
    let project = find_project(&j.project).ok_or(t!("CS2Cine project not found"))?;
    let pdir = project.parent().ok_or(t!("invalid project path"))?.to_path_buf();
    let scripts = pdir.join("Scripts");
    // installed project: after an app update, drop fresh scripts and materials into it
    install::sync_files(ver, &pdir)?;
    if crate::util::process_running("UnrealEditor.exe") {
        return Err(t!("close the Unreal Engine editor: the scene is rebuilt and saves the map level").into());
    }
    let ffmpeg = crate::ffmpeg::find(&j.hlae).ok_or(t!("no ffmpeg: set up HLAE in Settings"))?;

    let stamp = {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        format!("{t}")
    };
    let jobs = jobs_dir(Some(&pdir));
    clean_old_frames(&jobs);
    let dir = jobs.join(&stamp);
    let data = dir.join("data");
    let frames_dir = dir.join("frames");
    fs::create_dir_all(&frames_dir).map_err(|e| e.to_string())?;

    // 1. demo data
    emit("export", 0, 1);
    let info = crate::node::run("bodycam.cjs", &[&j.demo, &j.steamid, &j.start.to_string(), &j.end.to_string(), &data.display().to_string()])?;
    let info: serde_json::Value = serde_json::from_str(&info).unwrap_or_default();
    let map = info["map"].as_str().unwrap_or("");
    let Some(&(_, map_lvl)) = MAPS.iter().find(|(m, _)| *m == map) else {
        return Err(t!("map {map} isn't supported yet: the project only has {maps}", map, maps = MAPS.iter().map(|m| m.0).collect::<Vec<_>>().join(", ")));
    };
    if !pdir.join(format!("Content/Maps/{map_lvl}.umap")).exists() {
        return Err(t!("the project has no level {lvl}: download the map in the install block (the \"Update\" button)", lvl = map_lvl));
    }
    let total = ((j.end - j.start) as f64 / TICKRATE * FPS as f64) as i64 + 1;
    // every gun, grenade and C4 has a model (scene.py + weapons_plan.json) except Dual Berettas (shown as a Deagle)
    if let Some(w) = info["weapons"].as_object() {
        let all: u64 = w.values().filter_map(|v| v.as_u64()).sum();
        let part = |f: &dyn Fn(&str) -> bool| -> u64 { w.iter().filter(|(k, _)| f(&k.to_lowercase())).filter_map(|(_, v)| v.as_u64()).sum() };
        let elite = part(&|k| k == "dual berettas");
        if all > 0 && elite as f64 > all as f64 * 0.4 {
        on(Ev::Warning(t!("The player has Dual Berettas for {p}% of the moment: two pistols in hand aren't supported yet, it'll be a single Deagle", p = elite * 100 / all)));
        }
    }

    // 2. scene variables: bodycam look + this segment + the user's picks
    let mut env = read_env(&scripts.join("look_bodycam.env"));
    let rain = j.style == "rain";
    let lvl = if rain { rain_level(map_lvl) } else { map_lvl.to_string() };
    if rain {
        if !pdir.join(format!("Content/Maps/{lvl}.umap")).exists() || !scripts.join("look_rain.env").exists() {
            return Err(t!("the \"Cinema / after rain\" style isn't installed in the project: no level {lvl} or look_rain.env", lvl));
        }
        // on top of the bodycam look: the style's own variables replace ones with the same name
        for (k, v) in read_env(&scripts.join("look_rain.env")) {
            env.retain(|(a, _)| *a != k);
            env.push((k, v));
        }
    }
    let d = |f: &str| data.join(f).display().to_string();
    let set = |env: &mut Vec<(String, String)>, k: &str, v: String| { env.retain(|(a, _)| a != k); env.push((k.into(), v)); };
    for (k, v) in [
        // the demo's map level (look_rain.env on its own points at Dust2_HQ)
        ("CF_LEVEL", lvl.clone()),
        ("CF_CAM", d("cam.json")), ("CF_VMEV", d("vm_events.json")), ("CF_PLAYERS", d("players.json")),
        ("CF_SMOKES", if j.smoke { d("smokes.json") } else { String::new() }),
        ("CF_T0", j.start.to_string()), ("CF_T1", j.end.to_string()), ("CF_FPS", FPS.to_string()),
    // enemy animation baked in Blender exists only for the test segment; here clips are picked by speed
        ("CF_AGBAKE", "0".into()),
        ("CF_OUT", frames_dir.display().to_string().replace('\\', "/")),
        ("CF_BC_SHAKE", format!("{:.2}", j.shake.clamp(0.0, 2.0))),
        ("CF_TRACER", if j.tracers { "1" } else { "0" }.into()),
        ("CF_NADES", if j.nades { d("nades.json") } else { String::new() }),
        ("CF_BOMB", if j.nades { d("bomb.json") } else { String::new() }),
    // Unreal (and Zen) shader and asset cache goes in the project folder, not %LOCALAPPDATA% on the system drive
        ("UE-LocalDataCachePath", pdir.join("DerivedDataCache").display().to_string()),
    ] { set(&mut env, k, v); }
    if j.quality == "draft" {
        set(&mut env, "CF_RES", "1920x1080".into());
        set(&mut env, "CF_SPATIAL", "2".into());
    }

    let exe = cmd_exe(&engine);
    let uproject = project.display().to_string();
    let scene_log = dir.join("scene.log");
    emit("scene", 0, 1);
    let mut cmd = Command::new(&exe);
    cmd.arg(&uproject)
        .arg(format!("-ExecutePythonScript={}", scripts.join("scene.py").display()))
        .args(["-unattended", "-nosplash", "-nopause", "-stdout", "-FullStdOutLogOutput"])
        .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    run_ue(cmd, &scene_log, || {})?;
    let slog = fs::read(&scene_log).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    if !slog.contains("CF scene done") {
        return Err(t!("the scene didn't build in Unreal Engine: {err}", err = log_errors(&scene_log)));
    }

    // 3. frames: shader warm-up, then PNGs one by one
    let render_log = dir.join("render.log");
    let mut cmd = Command::new(&exe);
    cmd.arg(&uproject).arg(format!("/Game/Maps/{lvl}"))
        .args(["-game", "-MoviePipelineConfig=/Game/Seq/RenderCfg", "-LevelSequence=/Game/Seq/Shot", "-windowed", "-resX=1280", "-resY=720",
               "-RenderOffscreen", "-unattended", "-nosplash", "-NoTextureStreaming", "-log", "-stdout", "-FullStdOutLogOutput"])
        .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    emit("warmup", 0, total as u64);
    run_ue(cmd, &render_log, || {
        let n = count_png(&frames_dir);
        emit(if n == 0 { "warmup" } else { "render" }, n, total as u64);
    })?;
    let n = count_png(&frames_dir);
    if n == 0 {
        return Err(t!("Unreal Engine didn't write a single frame: {err}", err = log_errors(&render_log)));
    }

    // 4. video
    let first = fs::read_dir(&frames_dir).map_err(|e| e.to_string())?.filter_map(Result::ok)
        .filter_map(|e| e.file_name().to_string_lossy().strip_prefix("f_").and_then(|s| s.strip_suffix(".png")).and_then(|s| s.parse::<i64>().ok()))
        .min().unwrap_or(0);
    let fixed = fix_frames(&frames_dir, first, first + n as i64 - 1, |d| emit("fix", d, n));
    if fixed > 0 { log::warn!("bodycam: {fixed} broken frames replaced with neighbors"); }
    let out_dir = if j.out.trim().is_empty() { dir.clone() } else { PathBuf::from(&j.out) };
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let out = out_dir.join(format!("bodycam_{stamp}.mp4"));
    let mut filter = comp_filter(&scripts.join("comp_bodycam.txt"))?;
    add_blind(&mut filter, &data.join("blind.json"), j.start, first);
    add_scope(&mut filter, &data.join("scope.json"), j.start, first);
    // sound: player and enemy shots, grenades, bomb; if it fails the video is built silent, with a warning
    emit("sound", 0, 1);
    let audio = dir.join("audio.wav");
    let sound = ensure_sounds(&j.cs2, &pdir, &ffmpeg).and_then(|snd| crate::node::run("bodycam_audio.cjs",
        &[&data.display().to_string(), &snd.display().to_string(), &j.start.to_string(), &j.end.to_string(), &audio.display().to_string()]));
    let with_audio = match sound {
        Ok(_) => audio.exists(),
        Err(e) => { on(Ev::Warning(t!("the video will have no sound: {e}", e))); false }
    };
    // body camera mic: cut lows and highs, limiter
    if with_audio { filter.push_str(";[1:a]highpass=f=90,lowpass=f=11000,alimiter=limit=0.95[a]"); }
    emit("encode", 0, n);
    let mut cmd = Command::new(&ffmpeg);
    cmd.args(["-loglevel", "error", "-nostats", "-progress", "pipe:1", "-y", "-framerate", &FPS.to_string(), "-start_number", &first.to_string(), "-i"])
        .arg(frames_dir.join("f_%04d.png"));
    if with_audio { cmd.arg("-i").arg(&audio); }
    cmd.args(["-filter_complex", &filter, "-map", "[v]"]);
    if with_audio { cmd.args(["-map", "[a]", "-c:a", "aac", "-b:a", "192k", "-shortest"]); }
    cmd.args(["-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart"])
        .arg(&out)
        .stdout(Stdio::piped()).stderr(Stdio::piped());
    no_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| t!("couldn't start ffmpeg: {e}", e))?;
    // read errors on another thread so a full stderr buffer doesn't stall ffmpeg
    let err_pipe = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = err_pipe { use std::io::Read; let _ = e.read_to_string(&mut s); }
        s
    });
    if let Some(out_pipe) = child.stdout.take() {
        use std::io::BufRead;
        for line in std::io::BufReader::new(out_pipe).lines().map_while(Result::ok) {
            if CANCEL.load(Ordering::SeqCst) { let _ = child.kill(); break; }
            if let Some(v) = line.strip_prefix("frame=").and_then(|v| v.trim().parse::<u64>().ok()) { emit("encode", v, n); }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let err = err_thread.join().unwrap_or_default();
    if CANCEL.load(Ordering::SeqCst) {
        let _ = fs::remove_file(&out);
        return Err(t!("render stopped").into());
    }
    if !status.success() {
        return Err(t!("ffmpeg didn't build the video: {err}", err = err.lines().last().unwrap_or("")));
    }
    // frames weigh gigabytes and aren't needed once the video exists; data and logs stay for debugging
    let _ = fs::remove_dir_all(&frames_dir);
    emit("done", n, total as u64);
    Ok(out.display().to_string())
}

/// Picks on the Bodycam tab (bodycam.json, imported from cf-bodycam on first run)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cfg {
    /// engine folder, or empty to search
    pub engine: String,
    /// CS2Cine.uproject, or empty to search
    pub project: String,
    /// where to install (CS2Cine gets created inside)
    pub install_dir: String,
    /// "draft" or "final"
    pub quality: String,
    pub shake: f64,
}

impl Default for Cfg {
    fn default() -> Self {
        Cfg { engine: String::new(), project: String::new(), install_dir: String::new(), quality: "final".into(), shake: 1.0 }
    }
}

fn cfg_file() -> PathBuf {
    crate::util::data_dir().join("bodycam.json")
}

pub fn load_cfg() -> Cfg {
    let text = fs::read_to_string(cfg_file()).ok().or_else(|| crate::settings::legacy("cf-bodycam"));
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_cfg(c: &Cfg) {
    let p = cfg_file();
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    if let Ok(s) = serde_json::to_string_pretty(c) {
        let _ = fs::write(p, s);
    }
}

/// Whether a render is running (e.g. one started before leaving the tab)
pub fn running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}
