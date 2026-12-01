//! Wallpaper folder browsing and applying through Windows' IDesktopWallpaper.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::Shell::*;

use crate::util::{self, Wide};

pub fn list(folder: &str) -> Vec<PathBuf> {
    let dir = PathBuf::from(util::expand(folder));
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            util::is_image(p)
                && !matches!(
                    p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
                    Some("gif" | "heic")
                )
        })
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v
}

fn position(fit: &str) -> DESKTOP_WALLPAPER_POSITION {
    match fit {
        "fit" => DWPOS_FIT,
        "stretch" => DWPOS_STRETCH,
        "center" => DWPOS_CENTER,
        "span" => DWPOS_SPAN,
        "tile" => DWPOS_TILE,
        _ => DWPOS_FILL,
    }
}

/// Apply to every monitor. Runs on its own thread: COM wallpaper calls can take a moment.
pub fn apply(path: &Path, fit: &str) {
    let path = path.to_path_buf();
    let fit = fit.to_string();
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let res: windows::core::Result<()> = (|| {
            let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            dw.SetPosition(position(&fit))?;
            let w = Wide::path(&path);
            dw.SetWallpaper(windows::core::PCWSTR::null(), w.pcwstr())?;
            Ok(())
        })();
        if let Err(e) = res {
            crate::logf!("wallpaper: {e}");
        }
    });
}
