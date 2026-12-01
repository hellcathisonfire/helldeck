//! "Running apps": programs with a visible window (what you'd see in the taskbar), their memory,
//! and ending them. Sampled only while HellDeck is open.

use std::collections::HashMap;

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, TRUE};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub mem: u64,
}

/// Processes that are part of Windows' shell, not apps you'd want to end from here.
const SKIP: [&str; 9] = [
    "explorer.exe",
    "applicationframehost.exe",
    "textinputhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "systemsettings.exe",
    "lockapp.exe",
    "helldeck.exe",
];

unsafe extern "system" fn collect(hwnd: HWND, lp: LPARAM) -> BOOL {
    let out = &mut *(lp.0 as *mut Vec<HWND>);
    if !IsWindowVisible(hwnd).as_bool() {
        return TRUE;
    }
    if GetWindow(hwnd, GW_OWNER).map(|h| !h.0.is_null()).unwrap_or(false) {
        return TRUE;
    }
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0 {
        return TRUE;
    }
    if GetWindowTextLengthW(hwnd) == 0 {
        return TRUE;
    }
    let mut cloaked: u32 = 0;
    let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
    if cloaked != 0 {
        return TRUE;
    }
    out.push(hwnd);
    TRUE
}

fn image_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

fn memory(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let ok = K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb).as_bool();
        let _ = CloseHandle(h);
        if ok {
            c.PrivateUsage as u64
        } else {
            0
        }
    }
}

/// The exe's "File description" ("Discord" instead of "Discord.exe"), if it has one.
fn description(path: &str) -> Option<String> {
    unsafe {
        let p = crate::util::Wide::new(path);
        let size = GetFileVersionInfoSizeW(p.pcwstr(), None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(p.pcwstr(), 0, size, data.as_mut_ptr() as *mut _).ok()?;
        // first translation entry
        let mut tr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut tr_len = 0u32;
        let lang = if VerQueryValueW(data.as_ptr() as *const _, w!("\\VarFileInfo\\Translation"), &mut tr, &mut tr_len).as_bool() && tr_len >= 4 {
            let pair = std::slice::from_raw_parts(tr as *const u16, 2);
            format!("{:04x}{:04x}", pair[0], pair[1])
        } else {
            "040904b0".into()
        };
        let key = crate::util::Wide::new(&format!("\\StringFileInfo\\{lang}\\FileDescription"));
        let mut val: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if !VerQueryValueW(data.as_ptr() as *const _, PCWSTR(key.0.as_ptr()), &mut val, &mut len).as_bool() || len == 0 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(val as *const u16, len as usize));
        let s = s.trim_end_matches('\0').trim().to_string();
        (!s.is_empty() && s.len() < 40).then_some(s)
    }
}

#[derive(Default)]
pub struct Sampler {
    names: HashMap<String, String>,
}

impl Sampler {
    pub fn sample(&mut self) -> Vec<Proc> {
        let mut wins: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(collect), LPARAM(&mut wins as *mut _ as isize));
        }
        let me = std::process::id();
        let mut by_pid: HashMap<u32, usize> = HashMap::new(); // pid -> window count
        for h in wins {
            let mut pid = 0u32;
            unsafe {
                GetWindowThreadProcessId(h, Some(&mut pid));
            }
            if pid != 0 && pid != me {
                *by_pid.entry(pid).or_default() += 1;
            }
        }
        let mut out = Vec::new();
        for (pid, _windows) in by_pid {
            let Some(path) = image_path(pid) else { continue };
            let file = path.rsplit('\\').next().unwrap_or(&path).to_ascii_lowercase();
            if SKIP.contains(&file.as_str()) {
                continue;
            }
            let name = self
                .names
                .entry(path.clone())
                .or_insert_with(|| {
                    description(&path).unwrap_or_else(|| {
                        let stem = file.trim_end_matches(".exe");
                        let mut c = stem.chars();
                        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                    })
                })
                .clone();
            out.push(Proc { pid, name, mem: memory(pid), path });
        }
        // Several processes of one app (browsers) are listed once each window-owning process; sort by memory.
        out.sort_by(|a, b| b.mem.cmp(&a.mem));
        out
    }
}

/// End a process right away (like Task Manager's End task). Err = no permission (admin app).
pub fn kill(pid: u32) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|_| "needs admin".to_string())?;
        let r = TerminateProcess(h, 1).map_err(|e| e.to_string());
        let _ = CloseHandle(h);
        r
    }
}
