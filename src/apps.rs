//! Pinned apps: find shortcuts by name, launch them.

use std::path::{Path, PathBuf};

use windows::core::w;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::config::AppEntry;
use crate::util::{self, Wide};

#[derive(Clone, Debug)]
pub struct App {
    pub name: String,
    /// What gets launched (None = not found).
    pub target: Option<String>,
    pub args: Option<String>,
    /// What the icon is read from.
    pub icon_src: Option<String>,
    pub color: Option<String>,
}

fn search_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(a) = util::env("APPDATA") {
        let a = PathBuf::from(a);
        v.push(a.join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar"));
        v.push(a.join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    if let Some(p) = util::env("ProgramData") {
        v.push(PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"));
    }
    v.push(util::home().join("Desktop"));
    if let Some(p) = util::env("PUBLIC") {
        v.push(PathBuf::from(p).join("Desktop"));
    }
    v
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, out);
            }
        } else if matches!(
            p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).as_deref(),
            Some("lnk" | "url" | "exe" | "appref-ms")
        ) {
            out.push(p);
        }
    }
}

fn normalize(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Find a shortcut whose file name matches `name`: exact match first, then "starts with", then "contains".
pub fn find_shortcut(name: &str, files: &[PathBuf]) -> Option<PathBuf> {
    let want = normalize(name);
    if want.is_empty() {
        return None;
    }
    let stem = |p: &PathBuf| normalize(&p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
    let ok = |p: &&PathBuf| !stem(p).contains("uninstall");
    files
        .iter()
        .filter(ok)
        .find(|p| stem(p) == want)
        .or_else(|| files.iter().filter(ok).find(|p| stem(p).starts_with(&want)))
        .or_else(|| files.iter().filter(ok).find(|p| stem(p).contains(&want)))
        .cloned()
}

fn resolve_exe(p: &str) -> String {
    let expanded = util::expand(p);
    if expanded.starts_with("shell:") || Path::new(&expanded).is_absolute() {
        return expanded;
    }
    let win = util::env("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    for cand in [format!("{win}\\{expanded}"), format!("{win}\\System32\\{expanded}")] {
        if Path::new(&cand).exists() {
            return cand;
        }
    }
    expanded
}

pub fn resolve(entries: &[AppEntry]) -> Vec<App> {
    let mut files = Vec::new();
    for d in search_dirs() {
        walk(&d, 3, &mut files);
    }
    entries
        .iter()
        .map(|e| {
            let target = e
                .path
                .as_deref()
                .filter(|p| !p.trim().is_empty())
                .map(resolve_exe)
                .or_else(|| find_shortcut(e.find.as_deref().unwrap_or(&e.name), &files).map(|p| p.to_string_lossy().into()));
            let icon_src = e
                .icon
                .as_deref()
                .filter(|p| !p.trim().is_empty())
                .map(util::expand)
                .or_else(|| target.clone());
            App { name: e.name.clone(), target, args: e.args.clone(), icon_src, color: e.color.clone() }
        })
        .collect()
}

/// Shortcut path for an app name (same search as `find`).
pub fn find_by_name(name: &str) -> Option<String> {
    let mut files = Vec::new();
    for d in search_dirs() {
        walk(&d, 3, &mut files);
    }
    find_shortcut(name, &files).map(|p| p.to_string_lossy().into())
}

pub fn launch(app: &App) -> bool {
    let Some(t) = &app.target else { return false };
    shell_open(t, app.args.as_deref())
}

pub fn shell_open(target: &str, args: Option<&str>) -> bool {
    let t = Wide::new(target);
    let a = args.map(Wide::new);
    unsafe {
        let r = ShellExecuteW(
            None,
            w!("open"),
            t.pcwstr(),
            a.as_ref().map(|a| a.pcwstr()).unwrap_or(windows::core::PCWSTR::null()),
            None,
            SW_SHOWNORMAL,
        );
        r.0 as isize > 32
    }
}
