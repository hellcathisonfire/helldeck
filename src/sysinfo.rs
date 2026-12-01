//! CPU / RAM / GPU load. Only sampled while HellDeck is on screen.

use windows::core::w;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Debug, Default)]
pub struct SysInfo {
    pub cpu: f32,
    pub ram: f32,
    pub ram_used_gb: f32,
    pub gpu: Option<f32>,
}

pub struct Sampler {
    last: Option<(u64, u64, u64)>,
    gpu_query: isize,
    gpu_counter: isize,
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

impl Sampler {
    pub fn new() -> Self {
        let mut s = Sampler { last: None, gpu_query: 0, gpu_counter: 0 };
        unsafe {
            let mut q: isize = 0;
            if PdhOpenQueryW(windows::core::PCWSTR::null(), 0, &mut q) == 0 {
                let mut c: isize = 0;
                if PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) == 0 {
                    let _ = PdhCollectQueryData(q);
                    s.gpu_query = q;
                    s.gpu_counter = c;
                } else {
                    let _ = PdhCloseQuery(q);
                }
            }
        }
        s
    }

    pub fn sample(&mut self) -> SysInfo {
        let mut out = SysInfo::default();
        unsafe {
            let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let now = (ft(idle), ft(kernel), ft(user));
                if let Some(prev) = self.last {
                    let di = now.0.saturating_sub(prev.0) as f64;
                    let total = (now.1.saturating_sub(prev.1) + now.2.saturating_sub(prev.2)) as f64;
                    if total > 0.0 {
                        out.cpu = ((1.0 - di / total) * 100.0).clamp(0.0, 100.0) as f32;
                    }
                }
                self.last = Some(now);
            }
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                out.ram = m.dwMemoryLoad as f32;
                out.ram_used_gb = (m.ullTotalPhys - m.ullAvailPhys) as f32 / 1_073_741_824.0;
            }
            if self.gpu_query != 0 {
                out.gpu = self.gpu();
            }
        }
        out
    }

    unsafe fn gpu(&self) -> Option<f32> {
        let q = self.gpu_query;
        let c = self.gpu_counter;
        if PdhCollectQueryData(q) != 0 {
            return None;
        }
        let (mut size, mut count) = (0u32, 0u32);
        let _ = PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        if size == 0 {
            return Some(0.0);
        }
        let mut buf = vec![0u8; size as usize];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
            return None;
        }
        let slice = std::slice::from_raw_parts(items, count as usize);
        let total: f64 = slice.iter().map(|it| it.FmtValue.Anonymous.doubleValue).sum();
        Some(total.clamp(0.0, 100.0) as f32)
    }
}
