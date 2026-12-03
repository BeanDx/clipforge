// Почему CS2 закрылась посреди записи. Сама игра падает молча, но Windows записывает вылет в журнал:
// «Application Error» (1000) — какой модуль упал и с каким кодом, «Display» (4101) — драйвер видеокарты
// перестал отвечать и перезапустился (TDR). По модулю понятно, кто виноват: драйвер, HLAE или ReShade.
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::render::no_window;

// Строки ответа: «app|<модуль>|<код исключения>» и «tdr|»
fn query(since_secs: u64) -> String {
    let script = format!(
        "$s=(Get-Date).AddSeconds(-{since_secs}); \
Get-WinEvent -FilterHashtable @{{LogName='Application';ProviderName='Application Error';Id=1000;StartTime=$s}} -ErrorAction SilentlyContinue | Where-Object {{ $_.Properties[0].Value -eq 'cs2.exe' }} | Select-Object -First 1 | ForEach-Object {{ \"app|$($_.Properties[3].Value)|$($_.Properties[6].Value)\" }}; \
Get-WinEvent -FilterHashtable @{{LogName='System';ProviderName='Display';Id=4101;StartTime=$s}} -ErrorAction SilentlyContinue | Select-Object -First 1 | ForEach-Object {{ 'tdr|' }}"
    );
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", &script]);
    no_window(&mut cmd);
    cmd.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

// Почему упала игра: коротко (для уведомления в углу экрана) и полностью, с советом (для окна программы)
#[derive(Clone, Debug, PartialEq)]
pub struct Crash {
    pub short: String,
    pub full: String,
}

fn crash(short: String, hint: &str) -> Crash {
    let full = if hint.is_empty() { short.clone() } else { format!("{short}. {hint}") };
    Crash { short, full }
}

// Объяснение по ответу журнала; None — Windows ничего не записала
pub(crate) fn explain(out: &str) -> Option<Crash> {
    let tdr = out.lines().any(|l| l.trim().starts_with("tdr|"));
    let app = out.lines().find_map(|l| l.trim().strip_prefix("app|").map(|r| {
        let (m, code) = r.split_once('|').unwrap_or((r, ""));
        (m.trim().to_string(), code.trim().trim_start_matches("0x").to_lowercase())
    }));
    let gpu_hint = "Скорее всего, видеокарте не хватило памяти: поставь 60 fps готового видео или плавность поменьше, выключи Мега-качество и Cinematic RTX, обнови драйвер";
    if let Some((m, code)) = app {
        let l = m.to_lowercase();
        let has = |keys: &[&str]| keys.iter().any(|k| l.starts_with(k));
        return Some(if has(&["nvwgf2um", "nvd3dum", "nvoglv", "nvapi", "nvlddmkm", "nvgpucomp"]) {
            crash(format!("Упала в драйвере NVIDIA ({m})"), gpu_hint)
        } else if has(&["amdxx", "atidxx", "atiumd", "amdxc", "aticfx", "amdihk", "amd_ags"]) {
            crash(format!("Упала в драйвере AMD ({m})"), gpu_hint)
        } else if has(&["igd", "igxe", "igc", "intel"]) {
            crash(format!("Упала в драйвере встроенной Intel ({m})"), "CS2 должна идти на дискретной видеокарте: в настройках графики Windows поставь cs2.exe «Высокая производительность»")
        } else if l.starts_with("afxhooksource") {
            crash(format!("Упала в HLAE ({m})"), "Обычно так бывает после обновления CS2: обнови HLAE и запусти рендер ещё раз")
        } else if l.starts_with("reshade") {
            crash(format!("Упала в ReShade ({m})"), "Выключи Cinematic RTX и Мега-качество")
        } else if code == "c0000017" || code == "e0000008" {
            crash(format!("Не хватило памяти ({m})"), "Закрой лишние программы, поставь 60 fps готового видео или плавность поменьше")
        } else if tdr {
            crash("Драйвер видеокарты перестал отвечать и перезапустился".into(), gpu_hint)
        } else {
            crash(format!("Упала в модуле {m} (код {code})"), "")
        });
    }
    tdr.then(|| crash("Драйвер видеокарты перестал отвечать и перезапустился".into(), gpu_hint))
}

// Свежие дампы падения CS2 (пишет сама игра) — путь пригодится, если причину надо разбирать дальше
fn newest_dump(cs2: &Path, since: SystemTime) -> Option<String> {
    let game = cs2.ancestors().nth(3)?;
    [game.join("bin").join("win64"), game.join("csgo")].iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|it| it.flatten())
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("mdmp")))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(t, _)| *t >= since)
        .max_by_key(|(t, _)| *t)
        .map(|(_, p)| p.to_string_lossy().into_owned())
}

// Причина вылета с начала рендера. Windows пишет событие через секунду-другую после падения — ждём до ~6 с.
pub fn reason(since: SystemTime, cs2: &Path) -> Option<Crash> {
    let secs = since.elapsed().map_or(3600, |d| d.as_secs()) + 10;
    for attempt in 0..3 {
        if attempt > 0 { std::thread::sleep(Duration::from_secs(2)); }
        if let Some(r) = explain(&query(secs)) { return Some(r); }
    }
    newest_dump(cs2, since).map(|p| Crash {
        short: "Игра упала и оставила дамп падения".into(),
        full: format!("Windows причину не записала, но игра оставила дамп падения: {p}"),
    })
}

// ---- Запись видео внутри игры: ffmpeg, которого запускает HLAE ----
// Его ошибки нигде не видны, поэтому HLAE запускается с FFREPORT: ffmpeg сам пишет лог в папку записи.
// Путь не ASCII (кириллица в имени пользователя) — ffmpeg его из переменной среды не прочтёт, лога не будет.
pub fn ffreport(dir: &Path) -> Option<String> {
    let p = dir.to_string_lossy().replace('\\', "/");
    p.is_ascii().then(|| format!("file={}/{FFLOG}%p-%t.log:level=24", p.replace(':', "\\:")))
}

const FFLOG: &str = "ffmpeg_rec_";

fn fflogs(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir).map(|it| it.flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(FFLOG)))
        .collect()).unwrap_or_default()
}

pub fn remove_fflogs(dir: &Path) {
    for p in fflogs(dir) { let _ = std::fs::remove_file(p); }
}

// Понятная причина по тексту лога ffmpeg; None — ошибок в логе нет
pub(crate) fn explain_ffmpeg(log: &str) -> Option<String> {
    let bad = |l: &str| {
        let l = l.to_lowercase();
        ["error", "failed", "invalid", "out of memory", "cannot", "no capable", "not supported"].iter().any(|k| l.contains(k))
    };
    // первые строки отчёта — командная строка и версия, в них слова вроде «error» встречаются в опциях
    let lines: Vec<&str> = log.lines().filter(|l| !l.starts_with("ffmpeg started") && !l.starts_with("Command line") && !l.starts_with('"') && !l.starts_with("Report written")).filter(|l| bad(l)).collect();
    let first = lines.first()?;
    let all = lines.join("\n").to_lowercase();
    Some(if all.contains("out of memory") || all.contains("outofmemory") {
        "кодировщику видеокарты не хватило видеопамяти: её заняла игра".into()
    } else if all.contains("invalid level") || all.contains("invalid param") {
        "кодировщик видеокарты не принимает такое разрешение и частоту кадров".into()
    } else if all.contains("mfx") || all.contains("qsv") {
        "кодировщик встроенной Intel (Quick Sync) не запустился, обычно из-за старого драйвера Intel".into()
    } else if all.contains("nvenc") || all.contains("nvcuda") || all.contains("cuda") || all.contains("no capable devices") {
        "кодировщик NVIDIA (NVENC) не запустился: обнови драйвер NVIDIA".into()
    } else if all.contains("amf") {
        "кодировщик AMD (AMF) не запустился: обнови драйвер AMD".into()
    } else {
        format!("ошибка ffmpeg: {}", first.trim().chars().take(160).collect::<String>())
    })
}

// Причина из логов ffmpeg записи (первый лог с ошибкой)
pub fn encoder_error(dir: &Path) -> Option<String> {
    fflogs(dir).iter().filter_map(|p| std::fs::read(p).ok()).find_map(|b| explain_ffmpeg(&String::from_utf8_lossy(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_ffmpeg_errors() {
        let head = "ffmpeg started on 2026-12-03 at 20:01:02\nCommand line:\n\"ffmpeg.exe\" -f rawvideo -i pipe:0 -c:v h264_nvenc -loglevel error\n";
        assert!(explain_ffmpeg(&format!("{head}[h264_nvenc @ 0x1] OpenEncodeSessionEx failed: out of memory (10): (no details)\n")).unwrap().contains("видеопамяти"));
        assert!(explain_ffmpeg(&format!("{head}[h264_nvenc @ 0x1] InitializeEncoder failed: invalid param (8): Invalid Level.\n")).unwrap().contains("разрешение"));
        assert!(explain_ffmpeg(&format!("{head}[h264_qsv @ 0x1] Error initializing an internal MFX session: unsupported (-3)\n")).unwrap().contains("Intel"));
        assert!(explain_ffmpeg(&format!("{head}[h264_nvenc @ 0x1] Cannot load nvcuda.dll\n")).unwrap().contains("NVENC"));
        assert!(explain_ffmpeg(&format!("{head}pipe:0: Invalid data found when processing input\n")).unwrap().starts_with("ошибка ffmpeg"));
        // в логе только шапка — ошибки нет
        assert_eq!(explain_ffmpeg(head), None);
    }

    #[test]
    fn ffreport_escapes_drive_colon() {
        assert_eq!(ffreport(Path::new(r"D:\clips\.clipforge_tmp\x")).unwrap(), r"file=D\:/clips/.clipforge_tmp/x/ffmpeg_rec_%p-%t.log:level=24");
        assert_eq!(ffreport(Path::new(r"C:\Users\Макс\clips")), None);
    }

    #[test]
    fn explains_by_module() {
        let s = |out: &str| explain(out).unwrap().short;
        assert_eq!(s("app|nvwgf2umx.dll|0xc0000005\n"), "Упала в драйвере NVIDIA (nvwgf2umx.dll)");
        assert!(explain("app|nvwgf2umx.dll|c0000005").unwrap().full.contains("не хватило памяти"));
        assert!(s("app|amdxx64.dll|c0000005").contains("драйвере AMD"));
        assert!(s("app|AfxHookSource2.dll|c0000005").contains("HLAE"));
        assert!(s("app|ReShade64.dll|c0000005").contains("ReShade"));
        assert!(s("app|igd10iumd64.dll|c0000005").contains("Intel"));
        assert!(s("app|KERNELBASE.dll|c0000017").contains("Не хватило памяти"));
        assert!(s("app|engine2.dll|c0000005\ntdr|").contains("перезапустился"));
        let other = explain("app|engine2.dll|c0000005").unwrap();
        assert_eq!((other.short.as_str(), other.full.as_str()), ("Упала в модуле engine2.dll (код c0000005)", "Упала в модуле engine2.dll (код c0000005)"));
        assert!(s("tdr|\n").contains("перезапустился"));
        assert_eq!(explain(""), None);
    }

    // только чтение: вылеты CS2 за последние сутки на этом компьютере (cargo test -- --ignored --nocapture)
    #[test]
    #[ignore]
    fn show_crashes_here() {
        let out = query(86400);
        println!("raw: {out:?}\n-> {:?}", explain(&out));
    }
}
