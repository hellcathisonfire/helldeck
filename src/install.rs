//! `helldeck.exe --install` / `--uninstall`: per-user, no admin needed (except the optional
//! firewall rule LocalSend needs, which asks via UAC once).

use std::path::{Path, PathBuf};
use std::time::Duration;

use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::{IShellLinkW, ShellExecuteW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::app::HOST_CLASS;
use crate::util::{self, Wide};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

fn message(text: &str, error: bool) {
    let t = Wide::new(text);
    unsafe {
        MessageBoxW(None, t.pcwstr(), w!("HellDeck"), if error { MB_ICONERROR } else { MB_ICONINFORMATION });
    }
}

fn sendto_link() -> Option<PathBuf> {
    util::env("APPDATA").map(|a| PathBuf::from(a).join("Microsoft\\Windows\\SendTo\\HellDeck.lnk"))
}

fn legacy_sendto_link() -> Option<PathBuf> {
    util::env("APPDATA").map(|a| PathBuf::from(a).join("Microsoft\\Windows\\SendTo\\iPhone (HellDeck).lnk"))
}

fn startmenu_link() -> Option<PathBuf> {
    util::env("APPDATA").map(|a| PathBuf::from(a).join("Microsoft\\Windows\\Start Menu\\Programs\\HellDeck.lnk"))
}

fn style_link() -> Option<PathBuf> {
    util::env("APPDATA").map(|a| PathBuf::from(a).join("Microsoft\\Windows\\Start Menu\\Programs\\HellDeck taskbar style.lnk"))
}

fn make_link(link: &Path, target: &Path, args: &str, desc: &str) -> windows::core::Result<()> {
    unsafe {
        let sl: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let t = Wide::path(target);
        sl.SetPath(t.pcwstr())?;
        let a = Wide::new(args);
        sl.SetArguments(a.pcwstr())?;
        let d = Wide::new(desc);
        sl.SetDescription(d.pcwstr())?;
        sl.SetIconLocation(t.pcwstr(), 0)?;
        let pf: IPersistFile = sl.cast()?;
        let l = Wide::path(link);
        pf.Save(l.pcwstr(), true)?;
    }
    Ok(())
}

fn set_run(value: Option<&str>) {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, RUN_KEY, 0, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_err() {
            return;
        }
        match value {
            Some(v) => {
                let data: Vec<u16> = v.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
                let _ = RegSetValueExW(key, w!("HellDeck"), 0, REG_SZ, Some(bytes));
            }
            None => {
                let _ = RegDeleteValueW(key, w!("HellDeck"));
            }
        }
        let _ = RegCloseKey(key);
    }
}

fn running() -> bool {
    unsafe { FindWindowW(HOST_CLASS, None).map(|h| !h.0.is_null()).unwrap_or(false) }
}

fn wait_gone(ms: u64) -> bool {
    for _ in 0..(ms / 100) {
        if !running() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    !running()
}

/// Close every running HellDeck, whatever started it:
/// 1. ask it nicely, 2. force-close it, 3. if it runs as admin (a normal process can't touch it),
/// force-close it once more with a single UAC prompt.
pub fn stop_running() {
    if !running() {
        return;
    }
    unsafe {
        if let Ok(h) = FindWindowW(HOST_CLASS, None) {
            let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    if wait_gone(3000) {
        return;
    }
    let me = std::process::id();
    let filter = format!("PID ne {me}");
    let _ = util::hidden_command(&util::system32("taskkill.exe")).args(["/F", "/IM", "helldeck.exe", "/FI", &filter]).status();
    if wait_gone(2000) {
        return;
    }
    elevated_cmd(&format!("/c taskkill /F /IM helldeck.exe /FI \"PID ne {me}\""));
    wait_gone(15000);
}

/// Copy, retrying while Windows still holds the old file for a moment after the process exits.
fn copy_retry(src: &Path, dest: &Path) -> std::io::Result<()> {
    let mut last = None;
    for _ in 0..20 {
        match std::fs::copy(src, dest) {
            Ok(_) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(last.unwrap())
}

fn firewall_rule_exists() -> bool {
    util::hidden_command(&util::system32("netsh.exe"))
        .args(["advfirewall", "firewall", "show", "rule", "name=HellDeck LocalSend"])
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("53317"))
        .unwrap_or(false)
}

fn ask(text: &str) -> bool {
    let t = Wide::new(text);
    unsafe { MessageBoxW(None, t.pcwstr(), w!("HellDeck Setup"), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

fn elevated_cmd(args: &str) {
    let a = Wide::new(args);
    unsafe {
        ShellExecuteW(HWND::default(), w!("runas"), w!("cmd.exe"), a.pcwstr(), None, SW_HIDE);
    }
}

/// Full setup: confirm, close and remove whatever HellDeck is installed, install this one.
/// `interactive` = launched as HellDeck-Setup.exe by double-click (asks first).
pub fn install_with(interactive: bool) {
    let Ok(src) = std::env::current_exe() else { return };
    let dir = util::install_dir();
    let dest = dir.join("helldeck.exe");
    let version = env!("CARGO_PKG_VERSION");
    if interactive {
        let what = if dest.exists() || running() {
            format!("Install HellDeck {version}?\n\nThis closes and replaces the HellDeck already on this PC. Your settings, tasks and iPhone wallpaper are kept.")
        } else {
            format!("Install HellDeck {version}?\n\nIt starts with Windows and opens when you tap the Windows key. You can remove it any time from Settings › Apps or with helldeck.exe --uninstall.")
        };
        if !ask(&what) {
            return;
        }
    }
    if let Err(e) = std::fs::create_dir_all(&dir) {
        message(&format!("Couldn't create {}: {e}", dir.display()), true);
        return;
    }
    stop_running();
    if running() {
        message("The old HellDeck is still running and couldn't be closed. Close it in Task Manager and run Setup again.", true);
        return;
    }
    // Clear out the previous build (exe and any leftover from an update) and its old shortcuts.
    if !src.eq(&dest) {
        for f in ["helldeck.exe", "helldeck.exe.old"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
    }
    for l in [sendto_link(), legacy_sendto_link(), startmenu_link(), style_link()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    if !src.eq(&dest) {
        if let Err(e) = copy_retry(&src, &dest) {
            message(&format!("Couldn't copy HellDeck: {e}"), true);
            return;
        }
    }
    register_uninstall(&dest);
    set_run(Some(&format!("\"{}\"", dest.display())));
    if let Some(l) = sendto_link() {
        let _ = make_link(&l, &dest, "--send", "Send to your phone with HellDeck");
    }
    if let Some(l) = startmenu_link() {
        let _ = make_link(&l, &dest, "", "HellDeck");
    }
    if let Some(l) = style_link() {
        let _ = make_link(&l, &dest, "--taskbar-style", "Copy the HellDeck taskbar style for Windhawk");
    }
    let _ = crate::config::Config::load(); // writes the default config on first install
    // LocalSend needs inbound 53317 on private networks. Asks (UAC) only if the rule is missing.
    if !firewall_rule_exists() {
        elevated_cmd(
            "/c netsh advfirewall firewall add rule name=\"HellDeck LocalSend\" dir=in action=allow protocol=TCP localport=53317 profile=private & \
             netsh advfirewall firewall add rule name=\"HellDeck LocalSend\" dir=in action=allow protocol=UDP localport=53317 profile=private",
        );
    }
    // Start it through Explorer so it always runs as you, never as admin (even if Setup was elevated).
    let _ = std::process::Command::new(util::env("WINDIR").map(|w| format!("{w}\\explorer.exe")).unwrap_or_else(|| "explorer.exe".into()))
        .arg(&dest)
        .spawn();
    message(
        &format!(
            "HellDeck {version} is installed and running.\n\nTap the Windows key to open it.\nSettings: {}\n\nTo remove it: Settings › Apps › HellDeck.",
            crate::config::config_path().display()
        ),
        false,
    );
}

pub fn install() {
    install_with(false)
}

const UNINSTALL_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\HellDeck");

fn reg_str(key: HKEY, name: &str, value: &str) {
    let n = Wide::new(name);
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
        let _ = RegSetValueExW(key, n.pcwstr(), 0, REG_SZ, Some(bytes));
    }
}

/// Lists HellDeck in Settings › Apps, with a working Uninstall button.
fn register_uninstall(exe: &Path) {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, UNINSTALL_KEY, 0, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_err() {
            return;
        }
        let e = exe.display().to_string();
        reg_str(key, "DisplayName", "HellDeck");
        reg_str(key, "DisplayVersion", env!("CARGO_PKG_VERSION"));
        reg_str(key, "Publisher", "Hellcath");
        reg_str(key, "DisplayIcon", &e);
        reg_str(key, "InstallLocation", &exe.parent().map(|p| p.display().to_string()).unwrap_or_default());
        reg_str(key, "UninstallString", &format!("\"{e}\" --uninstall"));
        reg_str(key, "URLInfoAbout", "https://github.com/hellcathisonfire/helldeck");
        let one: u32 = 1;
        let b = std::slice::from_raw_parts(&one as *const u32 as *const u8, 4);
        let _ = RegSetValueExW(key, w!("NoModify"), 0, REG_DWORD, Some(b));
        let _ = RegSetValueExW(key, w!("NoRepair"), 0, REG_DWORD, Some(b));
        let _ = RegCloseKey(key);
    }
}

pub fn uninstall() {
    stop_running();
    set_run(None);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, UNINSTALL_KEY);
    }
    for l in [sendto_link(), legacy_sendto_link(), startmenu_link(), style_link()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    if firewall_rule_exists() {
        elevated_cmd("/c netsh advfirewall firewall delete rule name=\"HellDeck LocalSend\"");
    }
    let dir = util::install_dir();
    // Delete the folder after this process exits.
    let _ = util::hidden_command(&util::system32("cmd.exe"))
        .arg("/c")
        .arg(format!("ping 127.0.0.1 -n 3 > nul & rmdir /s /q \"{}\"", dir.display()))
        .spawn();
    message(
        &format!(
            "HellDeck was removed. Your Start menu is back to normal.\nYour settings stay in {} (delete that folder to remove them too).",
            util::appdata_dir().display()
        ),
        false,
    );
}
