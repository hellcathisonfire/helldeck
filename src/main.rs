#![windows_subsystem = "windows"]
//! HellDeck — a lightweight native Start-menu mod for Windows 11.

mod app;
mod apps;
mod claude;
mod clepsidra;
mod clipboard;
mod config;
mod devices;
mod gfx;
mod hellight;
mod install;
mod live;
mod localsend;
mod media;
mod panel;
mod procs;
mod shellimg;
mod sysinfo;
mod taskbar;
mod trigger;
mod ui;
mod update;
mod util;
mod wallpaper;

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, SendMessageW, MessageBoxW, MB_ICONWARNING, WM_COPYDATA};

fn running_host() -> Option<HWND> {
    unsafe { FindWindowW(app::HOST_CLASS, None).ok().filter(|h| !h.0.is_null()) }
}

/// `helldeck.exe --send <files…>` (Explorer "Send to" menu) hands the files to the running instance.
fn forward_send(files: &[String]) {
    let Some(host) = running_host() else {
        unsafe {
            MessageBoxW(None, w!("HellDeck isn't running."), w!("HellDeck"), MB_ICONWARNING);
        }
        return;
    };
    let joined: Vec<u16> = files.join("\n").encode_utf16().chain(std::iter::once(0)).collect();
    let cds = COPYDATASTRUCT {
        dwData: app::COPYDATA_SEND,
        cbData: (joined.len() * 2) as u32,
        lpData: joined.as_ptr() as *mut _,
    };
    unsafe {
        SendMessageW(host, WM_COPYDATA, WPARAM(0), LPARAM(&cds as *const _ as isize));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    // Renamed to HellDeck-Setup.exe (the release's setup download): double-click installs.
    let is_setup = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .map(|s| s.contains("setup"))
        .unwrap_or(false);
    if is_setup && args.is_empty() {
        return install::install_with(true);
    }
    match args.first().map(|s| s.as_str()) {
        Some("--install") => return install::install(),
        Some("--uninstall") => return install::uninstall(),
        Some("--send") => return forward_send(&args[1..]),
        Some("--taskbar-style") => return taskbar::run(),
        Some("--settings") => {
            apps::shell_open(&config::config_path().to_string_lossy(), None);
            return;
        }
        _ => {}
    }
    update::cleanup_old();

    unsafe {
        let updated = args.first().map(|a| a == "--updated").unwrap_or(false);
        let mut tries = 0;
        let mut _mutex = CreateMutexW(None, true, w!("Local\\HellDeck.SingleInstance"));
        // After an update the old instance may still be shutting down: wait for it.
        while updated && GetLastError() == ERROR_ALREADY_EXISTS && tries < 50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            _mutex = CreateMutexW(None, true, w!("Local\\HellDeck.SingleInstance"));
            tries += 1;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Second launch: just open the hub of the running instance.
            if let Some(h) = running_host() {
                let _ = PostMessageW(h, live::WM_HD_TOGGLE, WPARAM(1), LPARAM(0));
            }
            return;
        }
        app::run();
    }
}
