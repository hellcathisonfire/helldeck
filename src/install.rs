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

/// Ask a running instance to quit and wait for it.
pub fn stop_running() {
    unsafe {
        if let Ok(h) = FindWindowW(HOST_CLASS, None) {
            if !h.0.is_null() {
                let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
                for _ in 0..30 {
                    std::thread::sleep(Duration::from_millis(100));
                    if FindWindowW(HOST_CLASS, None).map(|h| h.0.is_null()).unwrap_or(true) {
                        break;
                    }
                }
            }
        }
    }
}

fn elevated_cmd(args: &str) {
    let a = Wide::new(args);
    unsafe {
        ShellExecuteW(HWND::default(), w!("runas"), w!("cmd.exe"), a.pcwstr(), None, SW_HIDE);
    }
}

pub fn install() {
    let Ok(src) = std::env::current_exe() else { return };
    let dir = util::install_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        message(&format!("Couldn't create {}: {e}", dir.display()), true);
        return;
    }
    stop_running();
    let dest = dir.join("helldeck.exe");
    if !src.eq(&dest) {
        if let Err(e) = std::fs::copy(&src, &dest) {
            message(&format!("Couldn't copy HellDeck: {e}"), true);
            return;
        }
    }
    set_run(Some(&format!("\"{}\"", dest.display())));
    if let Some(l) = sendto_link() {
        let _ = make_link(&l, &dest, "--send", "Send to your iPhone with HellDeck");
    }
    if let Some(l) = startmenu_link() {
        let _ = make_link(&l, &dest, "", "HellDeck");
    }
    if let Some(l) = style_link() {
        let _ = make_link(&l, &dest, "--taskbar-style", "Copy the HellDeck taskbar style for Windhawk");
    }
    let _ = crate::config::Config::load(); // writes the default config on first install
    // LocalSend needs inbound 53317 on private networks. One UAC prompt; skipping it is fine.
    elevated_cmd(
        "/c netsh advfirewall firewall delete rule name=\"HellDeck LocalSend\" & \
         netsh advfirewall firewall add rule name=\"HellDeck LocalSend\" dir=in action=allow protocol=TCP localport=53317 profile=private & \
         netsh advfirewall firewall add rule name=\"HellDeck LocalSend\" dir=in action=allow protocol=UDP localport=53317 profile=private",
    );
    let _ = std::process::Command::new(&dest).spawn();
    message(
        &format!(
            "HellDeck is installed and running.\n\nTap the Windows key to open it.\nSettings: {}\n\nTo remove it: helldeck.exe --uninstall",
            crate::config::config_path().display()
        ),
        false,
    );
}

pub fn uninstall() {
    stop_running();
    set_run(None);
    for l in [sendto_link(), startmenu_link(), style_link()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    elevated_cmd("/c netsh advfirewall firewall delete rule name=\"HellDeck LocalSend\"");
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
