//! Hellight: HellDeck's spotlight search (Win+Space).
//!
//! * Apps: everything in `shell:AppsFolder` — classic programs and Store apps alike, the same
//!   list the real Start menu uses.
//! * Files and folders: the Windows Search index, queried through a `search-ms:` shell folder
//!   (so nothing is crawled or indexed by HellDeck itself).
//! * A calculator for things like `12*8+4` and a web search fallback.

use std::sync::atomic::{AtomicU64, Ordering};

use windows::core::GUID;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;

use crate::live::{self, Shared};
use crate::util::{self, Wide};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Calc,
    App,
    File,
    Folder,
    Web,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub title: String,
    pub subtitle: String,
    /// What gets opened (path, shell:AppsFolder\<id>, URL) — or the value to copy for Calc.
    pub target: String,
    /// Where the icon comes from (empty = glyph).
    pub icon: String,
}

#[derive(Clone, Debug, Default)]
pub struct AppEntry {
    pub name: String,
    pub target: String,
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

unsafe fn display(item: &IShellItem, sigdn: SIGDN) -> Option<String> {
    let p = item.GetDisplayName(sigdn).ok()?;
    let s = util::from_wide_ptr(p);
    CoTaskMemFree(Some(p.0 as *const _));
    Some(s)
}

unsafe fn enumerate(folder: &str, max: usize, gen: Option<u64>) -> Vec<IShellItem> {
    let mut out = Vec::new();
    let w = Wide::new(folder);
    let Ok(root) = SHCreateItemFromParsingName::<_, _, IShellItem>(w.pcwstr(), None) else { return out };
    let Ok(en) = root.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems as *const GUID) else { return out };
    loop {
        if let Some(g) = gen {
            if GENERATION.load(Ordering::SeqCst) != g {
                break; // a newer query started
            }
        }
        let mut arr: [Option<IShellItem>; 1] = [None];
        let mut fetched = 0u32;
        if en.Next(&mut arr, Some(&mut fetched)).is_err() || fetched == 0 {
            break;
        }
        if let Some(it) = arr[0].take() {
            out.push(it);
        }
        if out.len() >= max {
            break;
        }
    }
    out
}

/// Load the list of installed apps (cheap enough to do each time Hellight opens).
pub fn load_apps(live: Shared) {
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let mut apps = Vec::new();
        for it in enumerate("shell:AppsFolder", 2000, None) {
            let (Some(name), Some(id)) = (display(&it, SIGDN_NORMALDISPLAY), display(&it, SIGDN_PARENTRELATIVEPARSING)) else {
                continue;
            };
            let low = name.to_lowercase();
            if low.contains("uninstall") || low.contains("desinstalar") || name.is_empty() {
                continue;
            }
            apps.push(AppEntry { name, target: format!("shell:AppsFolder\\{id}") });
        }
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
        live.lock().unwrap().hl_apps = apps;
        live::redraw();
    });
}

fn score(name: &str, q: &str) -> Option<u32> {
    let n = name.to_lowercase();
    if n == q {
        return Some(0);
    }
    if n.starts_with(q) {
        return Some(1);
    }
    if n.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        return Some(2);
    }
    // initials: "vsc" -> Visual Studio Code
    let initials: String = n.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect();
    if q.len() >= 2 && initials.starts_with(q) {
        return Some(3);
    }
    n.contains(q).then_some(4)
}

/// Instant results (calculator + apps). Files arrive later via `search_files`.
pub fn instant(query: &str, apps: &[AppEntry]) -> Vec<Item> {
    let q = query.trim().to_lowercase();
    let mut out = Vec::new();
    if q.is_empty() {
        return out;
    }
    if let Some(v) = calc(&q) {
        let s = if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 { format!("{}", v.round() as i64) } else { format!("{v:.6}").trim_end_matches('0').trim_end_matches('.').to_string() };
        out.push(Item { kind: Kind::Calc, title: format!("= {s}"), subtitle: "Enter copies the result".into(), target: s, icon: String::new() });
    }
    let mut hits: Vec<(u32, &AppEntry)> = apps.iter().filter_map(|a| score(&a.name, &q).map(|s| (s, a))).collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.name.len().cmp(&b.1.name.len())));
    for (_, a) in hits.into_iter().take(5) {
        out.push(Item { kind: Kind::App, title: a.name.clone(), subtitle: "App".into(), target: a.target.clone(), icon: a.target.clone() });
    }
    out
}

pub fn web_item(query: &str) -> Item {
    let q = query.trim();
    let enc: String = q
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else if b == b' ' { "+".into() } else { format!("%{b:02X}") })
        .collect();
    Item {
        kind: Kind::Web,
        title: format!("Search the web for \"{q}\""),
        subtitle: "Opens your browser".into(),
        target: format!("https://www.google.com/search?q={enc}"),
        icon: String::new(),
    }
}

/// Ask the Windows Search index for files/folders whose name matches. Results land in
/// `live.hl_files` (stale queries are dropped).
pub fn search_files(query: String, live: Shared) {
    let gen = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let q = query.trim().to_string();
    if q.chars().count() < 2 {
        let mut l = live.lock().unwrap();
        l.hl_files.clear();
        l.hl_files_for = q;
        return;
    }
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        // across all indexed locations; UTF-8 percent-encoded
        let enc: String = q
            .bytes()
            .map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
            .collect();
        let folder = format!("search-ms:query={enc}");
        let mut files = Vec::new();
        for it in enumerate(&folder, 8, Some(gen)) {
            let Some(path) = display(&it, SIGDN_FILESYSPATH) else { continue };
            let name = display(&it, SIGDN_NORMALDISPLAY).unwrap_or_else(|| path.rsplit('\\').next().unwrap_or(&path).to_string());
            let is_dir = std::path::Path::new(&path).is_dir();
            let parent = std::path::Path::new(&path).parent().map(|p| p.display().to_string()).unwrap_or_default();
            files.push(Item {
                kind: if is_dir { Kind::Folder } else { Kind::File },
                title: name,
                subtitle: shorten(&parent),
                icon: path.clone(),
                target: path,
            });
        }
        if GENERATION.load(Ordering::SeqCst) == gen {
            let mut l = live.lock().unwrap();
            l.hl_files = files;
            l.hl_files_for = q;
            drop(l);
            live::redraw();
        }
    });
}

fn shorten(p: &str) -> String {
    let home = util::home().display().to_string();
    if let Some(rest) = p.strip_prefix(&home) {
        return format!("~{rest}");
    }
    p.to_string()
}

// ── tiny calculator: + - * / ^ % ( ) and decimals (comma or dot) ──

pub fn calc(s: &str) -> Option<f64> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect::<String>().replace(',', ".").replace('x', "*");
    if s.is_empty() || !s.chars().any(|c| "+-*/^%".contains(c)) || !s.chars().all(|c| c.is_ascii_digit() || "+-*/^%.()".contains(c)) {
        return None;
    }
    let b = s.as_bytes();
    let mut i = 0usize;
    let v = expr(b, &mut i)?;
    (i == b.len() && v.is_finite()).then_some(v)
}

fn expr(b: &[u8], i: &mut usize) -> Option<f64> {
    let mut v = term(b, i)?;
    while *i < b.len() && (b[*i] == b'+' || b[*i] == b'-') {
        let op = b[*i];
        *i += 1;
        let r = term(b, i)?;
        v = if op == b'+' { v + r } else { v - r };
    }
    Some(v)
}

fn term(b: &[u8], i: &mut usize) -> Option<f64> {
    let mut v = power(b, i)?;
    while *i < b.len() && (b[*i] == b'*' || b[*i] == b'/' || b[*i] == b'%') {
        let op = b[*i];
        *i += 1;
        let r = power(b, i)?;
        v = match op {
            b'*' => v * r,
            b'/' => v / r,
            _ => v % r,
        };
    }
    Some(v)
}

fn power(b: &[u8], i: &mut usize) -> Option<f64> {
    let base = unary(b, i)?;
    if *i < b.len() && b[*i] == b'^' {
        *i += 1;
        let e = power(b, i)?;
        return Some(base.powf(e));
    }
    Some(base)
}

fn unary(b: &[u8], i: &mut usize) -> Option<f64> {
    if *i < b.len() && b[*i] == b'-' {
        *i += 1;
        return Some(-unary(b, i)?);
    }
    if *i < b.len() && b[*i] == b'(' {
        *i += 1;
        let v = expr(b, i)?;
        if *i < b.len() && b[*i] == b')' {
            *i += 1;
        }
        return Some(v);
    }
    let start = *i;
    while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.') {
        *i += 1;
    }
    std::str::from_utf8(&b[start..*i]).ok()?.parse().ok()
}

