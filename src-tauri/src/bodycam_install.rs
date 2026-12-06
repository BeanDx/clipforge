// Установка бодикама у нового пользователя: проект CS2Cine из ресурсов программы копируется на выбранный диск,
// а всё, что нельзя распространять (карта, руки и оружие, модели игроков), собирается из CS2 самого пользователя.
// Unreal Engine 5.8 пользователь ставит сам через Epic Games Launcher — его тоже нельзя распространять.
// Пройденные этапы и их версии записываются в <проект>/clipforge_install.json: прерванная установка продолжается
// с места, а после обновления программы пересобирается только то, что поменялось.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

static CANCEL: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

// Этапы по порядку и их версии; названия и подсказки — в Install.jsx.
// Подними версию этапа, когда он начинает собирать что-то новое (например, гранаты и C4 в руках): у пользователей
// пересоберётся только он. Новую большую вещь лучше сделать отдельным этапом — его докачают, не трогая остальное.
// "copy" — наши файлы проекта (скрипты, материалы): они обновляются сами с каждой версией программы (sync_files).
const STAGES: &[(&str, u32)] = &[("copy", 1), ("blender", 1), ("map", 1), ("hands", 1), ("nades", 1), ("agents", 1), ("shaders", 1)];
const STATE_FILE: &str = "clipforge_install.json";
const PROJECT: &str = "CS2Cine";
// примерно столько занимает собранный проект с исходниками моделей
const NEED_GB: f64 = 15.0;

fn project_dir(dir: &str) -> PathBuf {
    PathBuf::from(dir.trim()).join(PROJECT)
}

#[derive(Default)]
struct State {
    // версия программы, из которой скопированы наши файлы
    app: String,
    // этап -> собранная версия
    stages: std::collections::HashMap<String, u32>,
}

// None — установки здесь не было (или проект собран вручную, как у разработчика)
fn read_state(proj: &Path) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(proj.join(STATE_FILE)).ok()?).ok()?;
    let mut st = State { app: v["app"].as_str().unwrap_or("").to_string(), ..Default::default() };
    if let Some(m) = v["stages"].as_object() {
        for (k, n) in m { st.stages.insert(k.clone(), n.as_u64().unwrap_or(0) as u32); }
    } else if let Some(a) = v["done"].as_array() {
        // старый формат — просто список этапов
        for k in a.iter().filter_map(|x| x.as_str()) { st.stages.insert(k.to_string(), 1); }
    }
    Some(st)
}

fn write_state(proj: &Path, st: &State) -> Result<(), String> {
    let v = serde_json::json!({ "app": st.app, "stages": st.stages });
    fs::write(proj.join(STATE_FILE), v.to_string()).map_err(|e| format!("не удалось записать {STATE_FILE}: {e}"))
}

fn app_version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

// Этапы, которые нужно (до)собрать: новых нет в файле, у старых версия ниже нужной; файлы — если программа обновилась
fn pending(st: &State, ver: &str) -> Vec<&'static str> {
    STAGES.iter().filter(|(k, need)| {
        let have = st.stages.get(*k).copied().unwrap_or(0);
        have < *need || (*k == "copy" && st.app != ver)
    }).map(|(k, _)| *k).collect()
}

// Для bodycam_status: что из собранного из CS2 устарело в уже установленном проекте (свои файлы обновляются сами)
pub(crate) fn update_needed(app: &AppHandle, proj: &Path) -> Vec<String> {
    let Some(st) = read_state(proj) else { return vec![] };
    if st.stages.is_empty() { return vec![]; }
    pending(&st, &app_version(app)).into_iter().filter(|k| *k != "copy").map(String::from).collect()
}

// Перед рендером: программа обновилась — кладём в проект свежие скрипты и материалы (секунды, без вопросов)
pub(crate) fn sync_files(app: &AppHandle, proj: &Path) -> Result<(), String> {
    let Some(mut st) = read_state(proj) else { return Ok(()) };
    let ver = app_version(app);
    if st.app == ver { return Ok(()); }
    let src = bundled_project(app).ok_or("в программе нет проекта CS2Cine - переустанови clipforge")?;
    copy_project(&src, proj, |_, _| {})?;
    st.app = ver;
    st.stages.insert("copy".into(), STAGES[0].1);
    write_state(proj, &st)
}

#[derive(Serialize)]
struct Drive {
    root: String,
    free_gb: f64,
}

// Локальные диски со свободным местом (сменные и сетевые не предлагаем: проект большой и читается всё время)
fn drives() -> Vec<Drive> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    (b'C'..=b'Z').filter_map(|d| {
        let root = format!("{}:\\", d as char);
        let wide: Vec<u16> = std::ffi::OsStr::new(&root).encode_wide().chain(Some(0)).collect();
        // SAFETY: строка с нулём на конце; 3 = DRIVE_FIXED
        if unsafe { GetDriveTypeW(wide.as_ptr()) } != 3 { return None; }
        let free = crate::preflight::free_bytes(Path::new(&root))?;
        Some(Drive { root, free_gb: (free as f64 / 1e9 * 10.0).round() / 10.0 })
    }).collect()
}

#[derive(Serialize)]
pub struct InstallInfo {
    drives: Vec<Drive>,
    need_gb: f64,
    // этапы, уже собранные в выбранной папке в нужной версии
    done: Vec<String>,
    // этапы, собранные раньше, но в старой версии: их пересоберёт «Обновить»
    outdated: Vec<String>,
    // есть ли cs2.exe по пути из настроек: из его pak01 берутся карта, руки и модели
    cs2_ok: bool,
    running: bool,
}

#[tauri::command]
pub async fn bodycam_install_info(app: AppHandle, dir: String, cs2: String) -> InstallInfo {
    let ver = app_version(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let st = (!dir.trim().is_empty()).then(|| read_state(&project_dir(&dir))).flatten().unwrap_or_default();
        let todo = pending(&st, &ver);
        InstallInfo {
            drives: drives(),
            need_gb: NEED_GB,
            done: STAGES.iter().filter(|(k, _)| !todo.contains(k)).map(|(k, _)| k.to_string()).collect(),
            outdated: todo.iter().filter(|k| st.stages.contains_key(**k)).map(|k| k.to_string()).collect(),
            cs2_ok: !cs2.trim().is_empty() && Path::new(cs2.trim()).exists(),
            running: RUNNING.load(Ordering::SeqCst),
        }
    }).await.unwrap_or(InstallInfo { drives: vec![], need_gb: NEED_GB, done: vec![], outdated: vec![], cs2_ok: false, running: false })
}

#[derive(Deserialize)]
pub struct InstallJob {
    // папка, внутри которой появится CS2Cine (например D:\clipforge)
    dir: String,
    #[allow(dead_code)]
    engine: String,
    #[allow(dead_code)]
    cs2: String,
}

#[derive(Serialize, Clone)]
struct Progress {
    stage: &'static str,
    done: u64,
    total: u64,
}

// Проект в ресурсах установленной программы; в отладке — прямо из репозитория
fn bundled_project(app: &AppHandle) -> Option<PathBuf> {
    app.path().resource_dir().ok().map(|d| d.join("ue").join(PROJECT))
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
    list_files(src, &mut files).map_err(|e| format!("не удалось прочитать проект в ресурсах: {e}"))?;
    let total = files.len() as u64;
    for (i, f) in files.iter().enumerate() {
        if CANCEL.load(Ordering::SeqCst) { return Err("установка остановлена".into()); }
        let rel = f.strip_prefix(src).map_err(|e| e.to_string())?;
        let to = dst.join(rel);
        if let Some(p) = to.parent() { fs::create_dir_all(p).map_err(|e| format!("не удалось создать {}: {e}", p.display()))?; }
        fs::copy(f, &to).map_err(|e| format!("не удалось скопировать {}: {e}", rel.display()))?;
        progress(i as u64 + 1, total);
    }
    Ok(())
}

fn install(app: &AppHandle, j: InstallJob) -> Result<String, String> {
    let emit = |stage: &'static str, done: u64, total: u64| { let _ = app.emit("bodycam-install", Progress { stage, done, total }); };
    if j.dir.trim().is_empty() { return Err("не выбрана папка для установки".into()); }
    let proj = project_dir(&j.dir);
    let ver = app_version(app);
    let mut st = read_state(&proj).unwrap_or_default();
    if let Some(free) = crate::preflight::free_bytes(&proj) {
        if (free as f64 / 1e9) < NEED_GB && st.stages.is_empty() {
            return Err(format!("на диске свободно {:.1} ГБ, нужно ~{NEED_GB:.0} ГБ", free as f64 / 1e9));
        }
    }
    for stage in pending(&st, &ver) {
        if CANCEL.load(Ordering::SeqCst) { return Err("установка остановлена".into()); }
        emit(stage, 0, 0);
        match stage {
            "copy" => {
                let src = bundled_project(app).ok_or("в программе нет проекта CS2Cine - переустанови clipforge")?;
                copy_project(&src, &proj, |d, t| emit(stage, d, t))?;
            }
            _ => return Err(format!("этап \"{stage}\" еще не готов - появится в следующей версии")),
        }
        let need = STAGES.iter().find(|(k, _)| *k == stage).map_or(1, |s| s.1);
        st.stages.insert(stage.to_string(), need);
        if stage == "copy" { st.app = ver.clone(); }
        write_state(&proj, &st)?;
    }
    emit("done", 1, 1);
    Ok(proj.join("CS2Cine.uproject").display().to_string())
}

// Возвращает путь к CS2Cine.uproject — приложение запоминает его как проект бодикама
#[tauri::command]
pub async fn bodycam_install(app: AppHandle, job: InstallJob) -> Result<String, String> {
    if RUNNING.swap(true, Ordering::SeqCst) { return Err("установка бодикама уже идет".into()); }
    CANCEL.store(false, Ordering::SeqCst);
    let a = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || install(&a, job)).await.map_err(|e| e.to_string()).and_then(|r| r);
    RUNNING.store(false, Ordering::SeqCst);
    res
}

#[tauri::command]
pub fn bodycam_install_cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

// Лаунчер Epic (вкладка Unreal Engine) или страница его загрузки
#[tauri::command]
pub fn bodycam_open(url: String) -> Result<(), String> {
    if !(url.starts_with("com.epicgames.launcher://") || url.starts_with("https://store.epicgames.com/")) {
        return Err("неизвестная ссылка".into());
    }
    Command::new("explorer").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}
