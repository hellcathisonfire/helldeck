//! Updates from GitHub Releases. Uses curl.exe and tar.exe, both built into Windows 10/11,
//! and verifies the SHA-256 published next to the zip before swapping the exe.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::live::{self, Shared, UpdateInfo};
use crate::util;

fn version_tuple(v: &str) -> (u32, u32, u32) {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-']).map(|p| p.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

fn curl_text(url: &str) -> Option<String> {
    let out = util::hidden_command(&util::system32("curl.exe"))
        .args(["-s", "-L", "-m", "20", "-H", "User-Agent: HellDeck", "-H", "Accept: application/vnd.github+json", url])
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

fn curl_file(url: &str, dest: &Path) -> bool {
    util::hidden_command(&util::system32("curl.exe"))
        .args(["-s", "-L", "-f", "-m", "300", "-H", "User-Agent: HellDeck", "-o"])
        .arg(dest)
        .arg(url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn check(repo: &str) -> Option<UpdateInfo> {
    let body = curl_text(&format!("https://api.github.com/repos/{repo}/releases/latest"))?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let tag = v["tag_name"].as_str()?.to_string();
    if version_tuple(&tag) <= version_tuple(env!("CARGO_PKG_VERSION")) {
        return None;
    }
    let assets = v["assets"].as_array()?;
    let url_of = |pred: &dyn Fn(&str) -> bool| {
        assets
            .iter()
            .find(|a| a["name"].as_str().map(pred).unwrap_or(false))
            .and_then(|a| a["browser_download_url"].as_str())
            .map(String::from)
    };
    let zip = url_of(&|n: &str| n.ends_with(".zip"))?;
    let sha = url_of(&|n: &str| n.ends_with(".zip.sha256")).unwrap_or_default();
    Some(UpdateInfo { version: tag, zip_url: zip, sha_url: sha })
}

pub fn check_async(repo: String, auto_install: bool, live: Shared) {
    std::thread::spawn(move || {
        let found = check(&repo);
        let mut l = live.lock().unwrap();
        l.update = found.clone();
        drop(l);
        live::redraw();
        if let (Some(info), true) = (found, auto_install) {
            install_async(info, live);
        }
    });
}

fn status(live: &Shared, s: &str) {
    live.lock().unwrap().update_status = s.to_string();
    live::redraw();
}

pub fn install_async(info: UpdateInfo, live: Shared) {
    live.lock().unwrap().update = None;
    std::thread::spawn(move || {
        status(&live, "Downloading update…");
        match install(&info) {
            Ok(()) => {
                status(&live, "Restarting…");
                live::post(windows::Win32::UI::WindowsAndMessaging::WM_CLOSE, 0);
            }
            Err(e) => {
                util::log(&format!("update failed: {e}"));
                status(&live, &format!("Update failed: {e}"));
            }
        }
    });
}

fn install(info: &UpdateInfo) -> Result<(), String> {
    let tmp = std::env::temp_dir().join("helldeck-update");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let zip = tmp.join("helldeck.zip");
    if !curl_file(&info.zip_url, &zip) {
        return Err("download failed".into());
    }
    if info.sha_url.is_empty() {
        return Err("release has no .sha256 file".into());
    }
    let expected = curl_text(&info.sha_url).ok_or("checksum download failed")?;
    let expected = expected.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    let bytes = std::fs::read(&zip).map_err(|e| e.to_string())?;
    let actual: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if actual != expected {
        return Err("checksum mismatch".into());
    }
    let ok = util::hidden_command(&util::system32("tar.exe"))
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&tmp)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        return Err("couldn't unpack".into());
    }
    let new_exe = find_exe(&tmp).ok_or("no helldeck.exe in the zip")?;
    let cur = std::env::current_exe().map_err(|e| e.to_string())?;
    let old = cur.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    // A running exe can be renamed (not deleted), which frees its name for the new one.
    std::fs::rename(&cur, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::copy(&new_exe, &cur) {
        let _ = std::fs::rename(&old, &cur);
        return Err(e.to_string());
    }
    std::process::Command::new(&cur).arg("--updated").spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn find_exe(dir: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_exe(&p) {
                return Some(f);
            }
        } else if p.file_name().map(|n| n.eq_ignore_ascii_case("helldeck.exe")).unwrap_or(false) {
            return Some(p);
        }
    }
    None
}

/// Remove the previous exe left behind by an update.
pub fn cleanup_old() {
    if let Ok(cur) = std::env::current_exe() {
        let _ = std::fs::remove_file(cur.with_extension("exe.old"));
    }
}
