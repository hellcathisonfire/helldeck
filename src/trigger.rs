//! What opens HellDeck. Runs on its own thread so the low-level keyboard hook always
//! answers instantly (Windows drops slow hooks). Everything here is event-driven: no polling.
//!
//! * replace_start: a lone Win-key tap is swallowed (a no-op key is injected so Start stays shut)
//!   and HellDeck opens. Win+<key> shortcuts keep working. Clicking Start closes it and opens HellDeck.
//! * beside_start: Start opens normally; we're told when it shows/hides (cloak events).

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::live::{self, WM_HD_START_CLOSED, WM_HD_START_OPENED, WM_HD_TOGGLE};

pub const MODE_REPLACE: u8 = 0;
pub const MODE_BESIDE: u8 = 1;
pub const MODE_HOTKEY: u8 = 2;

static MODE: AtomicU8 = AtomicU8::new(MODE_REPLACE);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static OTHER: AtomicBool = AtomicBool::new(false);
static START_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn mode_from(s: &str) -> u8 {
    match s {
        "beside_start" => MODE_BESIDE,
        "hotkey_only" => MODE_HOTKEY,
        _ => MODE_REPLACE,
    }
}

pub fn set_mode(m: u8) {
    MODE.store(m, Ordering::SeqCst);
}

fn send_keys(keys: &[(u16, bool)]) {
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&(vk, up)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        })
        .collect();
    unsafe {
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && MODE.load(Ordering::Relaxed) == MODE_REPLACE {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        let injected = (k.flags.0 & LLKHF_INJECTED.0) != 0;
        if !injected {
            let msg = w.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
            if is_win {
                if down {
                    if !WIN_DOWN.swap(true, Ordering::Relaxed) {
                        OTHER.store(false, Ordering::Relaxed);
                    }
                } else {
                    if WIN_DOWN.load(Ordering::Relaxed) && !OTHER.load(Ordering::Relaxed) {
                        // A no-op key between Win-down and Win-up stops Windows opening Start.
                        send_keys(&[(0xE8, false), (0xE8, true)]);
                        live::post(WM_HD_TOGGLE, 0);
                    }
                    WIN_DOWN.store(false, Ordering::Relaxed);
                }
            } else if down && WIN_DOWN.load(Ordering::Relaxed) {
                OTHER.store(true, Ordering::Relaxed);
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}

fn is_start_window(hwnd: HWND) -> bool {
    if START_HWND.load(Ordering::Relaxed) == hwnd.0 as isize {
        return true;
    }
    unsafe {
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls);
        if n <= 0 || String::from_utf16_lossy(&cls[..n as usize]) != "Windows.UI.Core.CoreWindow" {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if ok && String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase().ends_with("startmenuexperiencehost.exe") {
            START_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
            return true;
        }
    }
    false
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if id_object != OBJID_WINDOW.0 || hwnd.0.is_null() || !is_start_window(hwnd) {
        return;
    }
    let mode = MODE.load(Ordering::Relaxed);
    if event == EVENT_OBJECT_UNCLOAKED {
        match mode {
            MODE_REPLACE => {
                // Start was opened with the mouse: close it and open HellDeck instead.
                send_keys(&[(VK_ESCAPE.0, false), (VK_ESCAPE.0, true)]);
                live::post(WM_HD_TOGGLE, 1);
            }
            MODE_BESIDE => live::post(WM_HD_START_OPENED, hwnd.0 as usize),
            _ => {}
        }
    } else if event == EVENT_OBJECT_CLOAKED && mode == MODE_BESIDE {
        live::post(WM_HD_START_CLOSED, 0);
    }
}

/// Start the trigger thread (hooks + its own message loop).
pub fn spawn() {
    std::thread::spawn(|| unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), None, 0);
        if hook.is_err() {
            crate::logf!("keyboard hook failed: {:?}", hook.err());
        }
        let _ev = SetWinEventHook(
            EVENT_OBJECT_CLOAKED,
            EVENT_OBJECT_UNCLOAKED,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        );
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

/// Parse "Ctrl+Alt+Space" into (modifiers, vk) for RegisterHotKey.
pub fn parse_hotkey(s: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut vk = None;
    for part in s.split('+').map(|p| p.trim().to_ascii_lowercase()) {
        match part.as_str() {
            "ctrl" | "control" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" => mods |= MOD_WIN,
            "space" => vk = Some(VK_SPACE.0 as u32),
            "enter" => vk = Some(VK_RETURN.0 as u32),
            "tab" => vk = Some(VK_TAB.0 as u32),
            p if p.len() == 1 => vk = p.chars().next().map(|c| c.to_ascii_uppercase() as u32),
            p if p.starts_with('f') => vk = p[1..].parse::<u32>().ok().filter(|n| (1..=24).contains(n)).map(|n| 0x6F + n),
            _ => {}
        }
    }
    vk.map(|v| (mods, v))
}
