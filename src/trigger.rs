//! What opens HellDeck. Runs on its own thread so the low-level keyboard hook always
//! answers instantly (Windows drops slow hooks). Everything here is event-driven: no polling.
//!
//! * replace_start: a lone Win-key tap is swallowed (a no-op key is injected so Start stays shut)
//!   and HellDeck opens. Win+<key> shortcuts keep working. Clicks on the taskbar's Start button are
//!   swallowed by a mouse hook (the button is located once via UI Automation), so the old menu never
//!   opens. If Start still opens some other way, it's closed and HellDeck opens instead.
//! * beside_start: Start opens normally; we're told when it shows/hides (cloak events).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU8, Ordering};

use windows::core::{w, BSTR, VARIANT};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_AutomationIdPropertyId};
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
static SWALLOW_UP: AtomicBool = AtomicBool::new(false);
static SWALLOW_SPACE_UP: AtomicBool = AtomicBool::new(false);
static HELLIGHT: AtomicBool = AtomicBool::new(true);

pub fn set_hellight(on: bool) {
    HELLIGHT.store(on, Ordering::SeqCst);
}
// Screen rectangle of the taskbar's Start button (physical px). right == 0 means unknown.
static SB_L: AtomicI32 = AtomicI32::new(0);
static SB_T: AtomicI32 = AtomicI32::new(0);
static SB_R: AtomicI32 = AtomicI32::new(0);
static SB_B: AtomicI32 = AtomicI32::new(0);

/// Last known Start button rectangle, if found.
pub fn start_button() -> Option<RECT> {
    let r = RECT {
        left: SB_L.load(Ordering::Relaxed),
        top: SB_T.load(Ordering::Relaxed),
        right: SB_R.load(Ordering::Relaxed),
        bottom: SB_B.load(Ordering::Relaxed),
    };
    (r.right > r.left && r.bottom > r.top).then_some(r)
}

/// Ask the taskbar (via UI Automation) where its Start button is. ~tens of ms; call off the UI path.
pub fn locate_start_button() -> bool {
    unsafe {
        let found = (|| -> Option<RECT> {
            let tray = FindWindowW(w!("Shell_TrayWnd"), None).ok().filter(|h| !h.0.is_null())?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = uia.ElementFromHandle(tray).ok()?;
            let cond = uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from("StartButton"))).ok()?;
            let el = root.FindFirst(TreeScope_Descendants, &cond).ok()?;
            let r = el.CurrentBoundingRectangle().ok()?;
            (r.right > r.left && r.bottom > r.top).then_some(r)
        })();
        match found {
            Some(r) => {
                SB_L.store(r.left, Ordering::Relaxed);
                SB_T.store(r.top, Ordering::Relaxed);
                SB_R.store(r.right, Ordering::Relaxed);
                SB_B.store(r.bottom, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }
}

/// Refresh the Start button position on a short-lived thread (with retries while Explorer starts).
pub fn locate_start_button_async() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::SeqCst) {
        return; // one search at a time
    }
    std::thread::spawn(|| unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        for _ in 0..20 {
            if locate_start_button() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(3));
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

fn in_start_button(pt: POINT) -> bool {
    start_button().map(|r| pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom).unwrap_or(false)
}

/// Swallow clicks on the real Start button so the old menu never opens; open HellDeck instead.
unsafe extern "system" fn mouse_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && MODE.load(Ordering::Relaxed) == MODE_REPLACE {
        let m = &*(l.0 as *const MSLLHOOKSTRUCT);
        let injected = (m.flags & LLMHF_INJECTED) != 0;
        if !injected {
            match w.0 as u32 {
                WM_LBUTTONDOWN if in_start_button(m.pt) => {
                    SWALLOW_UP.store(true, Ordering::Relaxed);
                    return LRESULT(1);
                }
                WM_LBUTTONUP if SWALLOW_UP.swap(false, Ordering::Relaxed) => {
                    live::post(WM_HD_TOGGLE, 0);
                    return LRESULT(1);
                }
                _ => {}
            }
        }
    }
    CallNextHookEx(None, code, w, l)
}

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
    // Win+Space opens Hellight (instead of switching keyboard layout), in every mode.
    if code == HC_ACTION as i32 && HELLIGHT.load(Ordering::Relaxed) {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        if (k.flags.0 & LLKHF_INJECTED.0) == 0 && k.vkCode == VK_SPACE.0 as u32 {
            let msg = w.0 as u32;
            let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let win_held = (GetAsyncKeyState(VK_LWIN.0 as i32) as u16 & 0x8000) != 0 || (GetAsyncKeyState(VK_RWIN.0 as i32) as u16 & 0x8000) != 0;
            if down && win_held {
                OTHER.store(true, Ordering::Relaxed); // so releasing Win doesn't also open the hub
                if !SWALLOW_SPACE_UP.swap(true, Ordering::Relaxed) {
                    // input from our own process lets the Hellight window take keyboard focus
                    send_keys(&[(0xE8, false), (0xE8, true)]);
                    live::post(crate::live::WM_HD_HELLIGHT, 0);
                }
                return LRESULT(1);
            }
            if !down && SWALLOW_SPACE_UP.swap(false, Ordering::Relaxed) {
                return LRESULT(1);
            }
        }
    }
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
        if let Err(e) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0) {
            crate::logf!("mouse hook failed: {e}");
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
