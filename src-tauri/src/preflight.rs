// Проверка системы перед рендером: лучше сказать заранее, чем упасть посреди записи.
// Место на диске (по оценке объёма сырой записи), доступ к папке, пути к игре и HLAE,
// драйвер видеокарты и работа от батареи. Ошибки (error) рендер не пускают, предупреждения (warn) — спрашивают.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use serde::{Deserialize, Serialize};

use crate::render::no_window;

#[derive(Serialize)]
pub struct Issue {
    level: &'static str, // "error" | "warn"
    // шаблон по-русски, переводится в интерфейсе (tr с подстановкой args)
    text: &'static str,
    args: Vec<String>,
}

fn issue(level: &'static str, text: &'static str, args: Vec<String>) -> Issue {
    Issue { level, text, args }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    out: String,
    cs2: String,
    hlae: String,
    demo: String,
    width: u32,
    height: u32,
    rec_fps: u32,
    // секунд записи всех клипов (с повторами); 0 — без записи (пересборка прошлого рендера)
    seconds: f64,
    // секунд записи самого длинного клипа: сырьё одновременно лежит только у пары клипов
    #[serde(default)]
    max_clip_seconds: f64,
    gpu: bool,
    // демка переписывается со скинами — рядом ляжет её копия
    skins: bool,
    // «Мега-качество»: width×height — уже двойной кадр; окно такого размера должно влезть в экран
    #[serde(default)]
    ultra: bool,
}

const GB: f64 = 1024.0 * 1024.0 * 1024.0;

fn gb(b: f64) -> String {
    format!("{:.1}", b / GB)
}

// Свободное место на диске папки (или ближайшей существующей родительской)
pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let existing = dir.ancestors().find(|p| p.exists())?;
    let wide: Vec<u16> = existing.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: строка с нулём на конце, указатели на живые переменные
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

// Сырая запись HLAE: на GPU q=18 ≈ 1.6 бита на пиксель (замер: 1280×960, 360 к/с, 91 с → 8.3 ГБ),
// на CPU (x264 crf 22 slow) ≈ 0.12.
fn raw_bytes(p: &Plan, seconds: f64) -> f64 {
    let bpp = if p.gpu { 1.6 } else { 0.12 };
    p.width as f64 * p.height as f64 * p.rec_fps as f64 * seconds * bpp / 8.0
}

// Сколько места нужно в пике. Сырьё каждого клипа удаляется (или уходит в кэш, пока есть место —
// см. KEEP_RAW_FREE в render.rs) сразу после склейки, поэтому одновременно лежат клип, который
// пишется, и предыдущий, который склеивается, — а не вся запись разом. Готовые клипы (обычная
// частота кадров, сжатие crf) весят около 1% сырья — кладём 2%.
fn estimate_bytes(p: &Plan) -> f64 {
    let clip = if p.max_clip_seconds > 0.0 { p.max_clip_seconds } else { p.seconds };
    raw_bytes(p, (clip * 2.0).min(p.seconds)) + raw_bytes(p, p.seconds) * 0.02
}

fn dir_bytes(dir: &Path) -> u64 {
    std::fs::read_dir(dir).map(|it| it.flatten().map(|e| match e.file_type() {
        Ok(t) if t.is_dir() => dir_bytes(&e.path()),
        _ => e.metadata().map(|m| m.len()).unwrap_or(0),
    }).sum()).unwrap_or(0)
}

pub(crate) fn writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() { return false; }
    let probe = dir.join(".clipforge_write_test");
    let ok = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: структура заполняется системой
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 { return false; }
    // ACLineStatus 0 — от батареи; BatteryFlag 128 — батареи нет вовсе
    s.ACLineStatus == 0 && s.BatteryFlag != 128
}

struct Gpu {
    name: String,
    date: String, // yyyy-MM-dd
    // видеопамять в байтах; None — драйвер не сообщил (бывает у встроенных)
    vram: Option<u64>,
}

// Видеопамять берём из реестра (HardwareInformation.qwMemorySize): AdapterRAM у Win32_VideoController
// 32-битный и больше 4 ГБ не показывает.
const GPU_QUERY: &str = "$m=@{}; Get-ChildItem 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | ForEach-Object { $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue; if ($p.DriverDesc -and $p.'HardwareInformation.qwMemorySize') { $m[$p.DriverDesc] = $p.'HardwareInformation.qwMemorySize' } }; \
Get-CimInstance Win32_VideoController | ForEach-Object { \"$($_.Name)|$(if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') })|$($m[$_.Name])\" }";

fn parse_gpu(line: &str) -> Option<Gpu> {
    let mut it = line.trim().splitn(3, '|');
    let name = it.next()?.trim().to_string();
    let date = it.next()?.trim().to_string();
    let vram = it.next().and_then(|v| v.trim().parse::<u64>().ok()).filter(|&v| v > 0);
    (!name.is_empty()).then_some(Gpu { name, date, vram })
}

// Видеокарты, даты драйверов и видеопамять. PowerShell запускается ~секунду, поэтому один раз за запуск программы.
fn gpus() -> &'static Vec<Gpu> {
    static GPUS: OnceLock<Vec<Gpu>> = OnceLock::new();
    GPUS.get_or_init(|| {
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", GPU_QUERY]);
        no_window(&mut cmd);
        let Ok(out) = cmd.output() else { return vec![] };
        String::from_utf8_lossy(&out.stdout).lines().filter_map(parse_gpu).collect()
    })
}

// Самая «большая» видеокарта и её память в ГБ (для требований рендера в Unreal Engine)
pub(crate) fn main_gpu() -> Option<(String, f64)> {
    let g = gpus().iter().filter(|g| g.vram.is_some()).max_by_key(|g| g.vram)?;
    Some((g.name.clone(), g.vram? as f64 / GB))
}

// Запись чаще этого (или «Мега-качество» — кадр вчетверо больше) на видеокарте меньше LOW_VRAM_GB
// уже рискованна: CS2, HLAE и кодировщик делят память, и игра молча вылетает в начале клипа
// (так было на RTX 3050 Laptop 4 ГБ: 240 fps × плавность 3 = 720 к/с)
const HEAVY_REC_FPS: u32 = 360;
const LOW_VRAM_GB: f64 = 6.0;

// Самая «большая» видеокарта (игра идёт на дискретной) и её память, если она мала для такой записи
fn low_vram(gpus: &[Gpu], rec_fps: u32, ultra: bool) -> Option<(String, f64)> {
    if rec_fps <= HEAVY_REC_FPS && !ultra { return None; }
    let g = gpus.iter().filter(|g| g.vram.is_some()).max_by_key(|g| g.vram)?;
    let gb = g.vram? as f64 / GB;
    // 4 ГБ карты драйвер показывает как 3.9–4.0
    (gb < LOW_VRAM_GB - 0.5).then(|| (g.name.clone(), gb))
}

// Названия видеокарт (для подсказки «Мега-качества»: где включить VSR / DSR)
pub(crate) fn gpu_names() -> Vec<String> {
    gpus().iter().map(|g| g.name.clone()).collect()
}

// Дней с 1970-01-01 для даты (алгоритм Хиннанта)
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn driver_age_days(date: &str) -> Option<i64> {
    let mut it = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64 / 86400;
    Some(now - days_from_civil(y, m, d))
}

fn check_gpus(v: &mut Vec<Issue>) {
    for g in gpus() {
        let lower = g.name.to_lowercase();
        if lower.contains("microsoft basic display") {
            v.push(issue("warn", "Драйвер видеокарты не установлен (стоит «{0}»): запись будет очень медленной, GPU-кодирование не заработает", vec![g.name.clone()]));
            continue;
        }
        // виртуальные адаптеры (Parsec, удалённый рабочий стол и т.п.) не проверяем
        let real = ["nvidia", "geforce", "radeon", "amd", "intel"].iter().any(|k| lower.contains(k));
        if !real { continue; }
        if let Some(age) = driver_age_days(&g.date).filter(|a| *a > 365) {
            v.push(issue("warn", "Драйвер {0} от {1} — ему больше {2} мес. Со старым драйвером CS2 и кодировщик видео чаще падают", vec![g.name.clone(), g.date.clone(), (age / 30).to_string()]));
        }
    }
}

fn run(p: &Plan) -> Vec<Issue> {
    let mut v = Vec::new();
    let recording = p.seconds > 0.0;
    if recording {
        if !Path::new(&p.cs2).is_file() {
            v.push(issue("error", "Не найден cs2.exe: {0}. Укажи путь в «Настройках»", vec![p.cs2.clone()]));
        }
        if !Path::new(&p.hlae).is_file() {
            v.push(issue("error", "Не найден HLAE.exe: {0}. Укажи путь в «Настройках»", vec![p.hlae.clone()]));
        }
        if !p.demo.is_empty() && !Path::new(&p.demo).is_file() {
            v.push(issue("error", "Демка пропала с диска: {0}", vec![p.demo.clone()]));
        }
    }
    let out = PathBuf::from(&p.out);
    if p.out.trim().is_empty() || !writable(&out) {
        v.push(issue("error", "Нет доступа на запись в папку хайлайтов: {0}. Выбери другую в «Настройках»", vec![p.out.clone()]));
    } else if let Some(mut free) = free_bytes(&out).map(|f| f as f64) {
        // сырьё прошлого рендера (для «Пересобрать без игры») новая запись удаляет в самом начале
        if recording { free += dir_bytes(&out.join(crate::render::LAST_DIR)) as f64; }
        let mut need = estimate_bytes(p);
        if p.skins {
            need += std::fs::metadata(&p.demo).map(|m| m.len() as f64).unwrap_or(0.0);
        }
        need += 0.5 * GB;
        if free < need {
            v.push(issue("error", "Мало места на диске: свободно {0} ГБ, а для записи нужно около {1} ГБ. Освободи место или выбери папку на другом диске", vec![gb(free), gb(need)]));
        } else if free - need < 3.0 * GB {
            v.push(issue("warn", "Места на диске впритык: свободно {0} ГБ, запись займёт около {1} ГБ", vec![gb(free), gb(need)]));
        }
    }
    if recording {
        check_gpus(&mut v);
        if let Some((name, mem)) = low_vram(gpus(), p.rec_fps, p.ultra) {
            let text = if p.ultra {
                "У {0} всего {1} ГБ видеопамяти, а запись пойдёт в {2} кадров/с в двойном разрешении. CS2 может молча вылететь в начале клипа. Выключи Мега-качество и Cinematic RTX, поставь 60 fps готового видео или плавность поменьше"
            } else {
                "У {0} всего {1} ГБ видеопамяти, а запись пойдёт в {2} кадров/с. CS2 может молча вылететь в начале клипа. Поставь 60 fps готового видео или плавность поменьше, выключи Cinematic RTX"
            };
            v.push(issue("warn", text, vec![name, format!("{mem:.0}"), p.rec_fps.to_string()]));
        }
        if p.ultra && !crate::display::can_fit(p.width, p.height) {
            v.push(issue("warn", "Для Мега-качества нужен экран больше {0}x{1}, а таких режимов нет. Включи AMD VSR (Adrenalin → шестеренка → Display → Virtual Super Resolution) или NVIDIA DSR - иначе клипы запишутся в обычном разрешении", vec![p.width.to_string(), p.height.to_string()]));
        }
        if on_battery() {
            v.push(issue("warn", "Ноутбук работает от батареи: видеокарта может сбросить частоты, и запись пойдёт медленнее. Лучше подключить зарядку", vec![]));
        }
    }
    v
}

#[tauri::command]
pub async fn preflight(plan: Plan) -> Vec<Issue> {
    tauri::async_runtime::spawn_blocking(move || run(&plan)).await.unwrap_or_default()
}

// Быстрая сводка для «Настроек»: видеокарты с датами драйверов и свободное место в папке хайлайтов
#[derive(Serialize)]
pub struct SystemInfo {
    gpus: Vec<(String, String)>,
    free_gb: Option<String>,
    battery: bool,
}

#[tauri::command]
pub async fn system_info(out: String) -> SystemInfo {
    tauri::async_runtime::spawn_blocking(move || SystemInfo {
        gpus: gpus().iter().map(|g| (g.name.clone(), g.date.clone())).collect(),
        free_gb: free_bytes(Path::new(&out)).map(|f| gb(f as f64)),
        battery: on_battery(),
    }).await.unwrap_or(SystemInfo { gpus: vec![], free_gb: None, battery: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: u64 = 1024 * 1024 * 1024;

    fn gpu(name: &str, vram: Option<u64>) -> Gpu {
        Gpu { name: name.into(), date: "2025-01-01".into(), vram }
    }

    #[test]
    fn parses_gpu_lines() {
        let g = parse_gpu("NVIDIA GeForce RTX 3050 Laptop GPU|2025-03-10|4294967296").unwrap();
        assert_eq!((g.name.as_str(), g.date.as_str(), g.vram), ("NVIDIA GeForce RTX 3050 Laptop GPU", "2025-03-10", Some(4 * G)));
        // у встроенной памяти в реестре может не быть
        assert_eq!(parse_gpu("Intel(R) UHD Graphics|2022-05-01|").unwrap().vram, None);
        assert!(parse_gpu("|2022-05-01|").is_none());
    }

    #[test]
    fn warns_on_heavy_recording_with_little_vram() {
        let laptop = [gpu("Intel(R) UHD Graphics", None), gpu("NVIDIA GeForce RTX 3050 Laptop GPU", Some(4 * G))];
        // 240 fps × плавность 3
        let (name, gb) = low_vram(&laptop, 720, false).unwrap();
        assert_eq!(name, "NVIDIA GeForce RTX 3050 Laptop GPU");
        assert_eq!(format!("{gb:.0}"), "4");
        // 60 × 3 и 120 × 3 — обычная запись, молчим
        assert!(low_vram(&laptop, 360, false).is_none());
        // Мега-качество тяжёлое при любой частоте
        assert!(low_vram(&laptop, 180, true).is_some());
        // большой карте — без предупреждения; без данных о памяти — тоже
        assert!(low_vram(&[gpu("AMD Radeon RX 9070 GRE", Some(12 * G))], 960, true).is_none());
        assert!(low_vram(&[gpu("NVIDIA GeForce RTX 3050", None)], 960, true).is_none());
        // 6 ГБ — уже нормально
        assert!(low_vram(&[gpu("NVIDIA GeForce RTX 3060 Laptop GPU", Some(6 * G))], 720, false).is_none());
    }

    // только чтение: что видно на этом компьютере (cargo test -- --ignored --nocapture)
    #[test]
    #[ignore]
    fn show_gpus_here() {
        for g in gpus() { println!("{} | {} | {:?}", g.name, g.date, g.vram.map(|v| v as f64 / GB)); }
    }
}
