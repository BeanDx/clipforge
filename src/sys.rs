// How much the app itself uses: memory (working set and private) and CPU
use std::time::Instant;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

pub struct Meter {
    last_cpu: u64,
    last_at: Instant,
    cores: f32,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Sample {
    pub ws_mb: f32,
    pub private_mb: f32,
    pub cpu: f32,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn cpu_100ns() -> u64 {
    unsafe {
        let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut c, mut e, mut k, mut u) = (z, z, z, z);
        GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u);
        ft(k) + ft(u)
    }
}

impl Meter {
    pub fn new() -> Self {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
        Self { last_cpu: cpu_100ns(), last_at: Instant::now(), cores }
    }
    pub fn sample(&mut self) -> Sample {
        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        unsafe {
            GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc as *mut _ as *mut PROCESS_MEMORY_COUNTERS, pmc.cb);
        }
        let now = Instant::now();
        let cpu = cpu_100ns();
        let wall = now.duration_since(self.last_at).as_secs_f32();
        let used = (cpu - self.last_cpu) as f32 / 1e7;
        self.last_cpu = cpu;
        self.last_at = now;
        Sample {
            ws_mb: pmc.WorkingSetSize as f32 / 1048576.0,
            private_mb: pmc.PrivateUsage as f32 / 1048576.0,
            cpu: if wall > 0.0 { used / wall / self.cores * 100.0 } else { 0.0 },
        }
    }
}
