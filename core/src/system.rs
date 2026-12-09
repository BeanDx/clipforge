// System summary for Settings: GPUs and driver dates, free space, power source.
use crate::util::no_window;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

#[derive(Clone, Debug, Default)]
pub struct Gpu {
    pub name: String,
    pub date: String, // yyyy-MM-dd
    // VRAM in bytes; None when the driver doesn't report it (happens with integrated GPUs)
    pub vram: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub gpus: Vec<Gpu>,
    pub free_gb: Option<f64>,
    pub battery: bool,
}

// VRAM comes from the registry (HardwareInformation.qwMemorySize): Win32_VideoController.AdapterRAM
// is 32-bit and can't show more than 4 GB.
const GPU_QUERY: &str = "$m=@{}; Get-ChildItem 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | ForEach-Object { $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue; if ($p.DriverDesc -and $p.'HardwareInformation.qwMemorySize') { $m[$p.DriverDesc] = $p.'HardwareInformation.qwMemorySize' } }; \
Get-CimInstance Win32_VideoController | ForEach-Object { \"$($_.Name)|$(if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') })|$($m[$_.Name])\" }";

fn parse_gpu(line: &str) -> Option<Gpu> {
    let mut it = line.trim().splitn(3, '|');
    let name = it.next()?.trim().to_string();
    let date = it.next()?.trim().to_string();
    let vram = it.next().and_then(|v| v.trim().parse::<u64>().ok()).filter(|&v| v > 0);
    (!name.is_empty()).then_some(Gpu { name, date, vram })
}

// PowerShell takes about a second to start, so this runs once per app launch.
pub fn gpus() -> &'static Vec<Gpu> {
    static GPUS: OnceLock<Vec<Gpu>> = OnceLock::new();
    GPUS.get_or_init(|| {
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", GPU_QUERY]);
        no_window(&mut cmd);
        let Ok(out) = cmd.output() else { return vec![] };
        String::from_utf8_lossy(&out.stdout).lines().filter_map(parse_gpu).collect()
    })
}

// Free space on the folder's drive (or its nearest existing parent)
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let existing = dir.ancestors().find(|p| p.exists())?;
    let wide: Vec<u16> = existing.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

pub fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return false;
    }
    // ACLineStatus 0 means on battery; BatteryFlag 128 means there's no battery at all
    s.ACLineStatus == 0 && s.BatteryFlag != 128
}

pub fn info(out: &str) -> SystemInfo {
    SystemInfo {
        gpus: gpus().clone(),
        free_gb: free_bytes(Path::new(out)).map(|b| (b as f64 / 1024f64.powi(3) * 10.0).round() / 10.0),
        battery: on_battery(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gpu_lines() {
        let g = parse_gpu("NVIDIA GeForce RTX 3050 Laptop GPU|2025-03-10|4294967296").unwrap();
        assert_eq!((g.name.as_str(), g.date.as_str(), g.vram), ("NVIDIA GeForce RTX 3050 Laptop GPU", "2025-03-10", Some(4294967296)));
        assert_eq!(parse_gpu("Intel(R) UHD Graphics|2022-05-01|").unwrap().vram, None);
        assert!(parse_gpu("|2022-05-01|").is_none());
    }
}
