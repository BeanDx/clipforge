// «Как в игре»: интерфейс игрока вместо интерфейса наблюдателя (команда mirv_pov).
// В официальной HLAE для CS2 её нет — наш AfxHookSource2.dll собран из исходников HLAE (MIT)
// с mirv_pov (pov/README.md). Папку HLAE пользователя не трогаем: рядом собирается её копия
// %LOCALAPPDATA%\clipforge\hlae-pov — x64 с нашим хуком, а resources и ffmpeg ссылками на настоящую
// HLAE. Хук сам считает папкой HLAE ту, что выше его x64, поэтому шейдеры, скрипты и ffmpeg берутся оттуда.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use crate::render::no_window;

static POV_DIR: OnceLock<PathBuf> = OnceLock::new();

// папка pov в ресурсах установленной программы (lib.rs); без неё — src-tauri/pov из исходников
pub fn set_pov_dir(dir: PathBuf) {
    let _ = POV_DIR.set(dir);
}

fn bundled_dll() -> PathBuf {
    POV_DIR.get().filter(|d| d.exists()).cloned()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("pov"))
        .join("AfxHookSource2.dll")
}

fn own_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("clipforge").join("hlae-pov")
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.len() == y.len() && x.modified().ok() == y.modified().ok(),
        _ => false,
    }
}

fn copy_if_changed(from: &Path, to: &Path) -> Result<(), String> {
    if same_file(from, to) { return Ok(()); }
    fs::copy(from, to).map_err(|e| format!("{}: {e}", to.display()))?;
    // время изменения как у оригинала — по нему в следующий раз видно, что копия свежая
    if let Ok(t) = fs::metadata(from).and_then(|m| m.modified()) {
        let _ = fs::File::options().write(true).open(to).and_then(|f| f.set_modified(t));
    }
    Ok(())
}

// ссылка-соединение (junction) на папку HLAE: прав администратора не нужно, места не занимает
fn link_dir(link: &Path, target: &Path) -> Result<(), String> {
    if !target.exists() { return Ok(()); }
    if link.exists() || fs::symlink_metadata(link).is_ok() {
        // ссылка на ту же папку — ничего не делаем; на другую (HLAE переехала) — пересоздаём
        if fs::canonicalize(link).ok() == fs::canonicalize(target).ok() { return Ok(()); }
        let _ = fs::remove_dir(link);
    }
    let mut cmd = Command::new("cmd");
    cmd.arg("/c").arg("mklink").arg("/J").arg(link).arg(target);
    no_window(&mut cmd);
    let ok = cmd.output().map(|o| o.status.success()).unwrap_or(false);
    if ok { Ok(()) } else { Err(format!("не удалось создать ссылку {}", link.display())) }
}

// Готовит копию HLAE с mirv_pov и возвращает путь к её хуку (для -hookDllPath)
pub fn prepare(hlae_dir: &Path) -> Result<PathBuf, String> {
    let ours = bundled_dll();
    if !ours.exists() { return Err("в программе нет хука HLAE с mirv_pov (pov\\AfxHookSource2.dll)".into()); }
    let src_x64 = hlae_dir.join("x64");
    if !src_x64.is_dir() { return Err(format!("нет папки x64 у HLAE: {}", hlae_dir.display())); }
    let dir = own_dir();
    let x64 = dir.join("x64");
    fs::create_dir_all(&x64).map_err(|e| e.to_string())?;
    // библиотеки, которые хук подгружает рядом с собой (OpenEXR, рантайм MSVC и т. п.)
    for e in fs::read_dir(&src_x64).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        if !p.is_file() { continue; }
        let name = e.file_name();
        if name.to_string_lossy().eq_ignore_ascii_case("AfxHookSource2.dll") { continue; }
        copy_if_changed(&p, &x64.join(&name))?;
    }
    copy_if_changed(&ours, &x64.join("AfxHookSource2.dll"))?;
    for sub in ["resources", "ffmpeg"] {
        link_dir(&dir.join(sub), &hlae_dir.join(sub))?;
    }
    Ok(x64.join("AfxHookSource2.dll"))
}
