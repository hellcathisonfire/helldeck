//! Data shared between background workers and the UI thread.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::claude::ClaudeInfo;
use crate::devices::DeviceInfo;
use crate::gfx::Img;
use crate::localsend::Peer;
use crate::media::MediaInfo;
use crate::sysinfo::SysInfo;

pub const WM_HD_TOGGLE: u32 = WM_APP + 1;
pub const WM_HD_REDRAW: u32 = WM_APP + 2;
pub const WM_HD_START_OPENED: u32 = WM_APP + 3;
pub const WM_HD_START_CLOSED: u32 = WM_APP + 4;
pub const WM_HD_HIDE: u32 = WM_APP + 5;
pub const WM_HD_HELLIGHT: u32 = WM_APP + 6;

#[derive(Clone, Debug, Default)]
pub struct UpdateInfo {
    pub version: String,
    pub zip_url: String,
    pub sha_url: String,
}

#[derive(Default)]
pub struct Live {
    pub media: Option<MediaInfo>,
    pub sys: SysInfo,
    pub devices: DeviceInfo,
    pub claude: ClaudeInfo,
    /// Decoded images keyed by source ("art", icon paths, thumbnail paths).
    pub images: HashMap<String, Img>,
    pub wallpapers: Vec<PathBuf>,
    pub peers: Vec<Peer>,
    pub phone_event: String,
    pub phone_busy: bool,
    pub recent_photos: Vec<PathBuf>,
    pub recent_cleared_at: i64,
    pub downloads: crate::clepsidra::Downloads,
    pub procs: Vec<crate::procs::Proc>,
    pub hl_apps: Vec<crate::hellight::AppEntry>,
    pub hl_files: Vec<crate::hellight::Item>,
    pub hl_files_for: String,
    pub update: Option<UpdateInfo>,
    pub update_status: String,
}

pub type Shared = Arc<Mutex<Live>>;

static HOST: AtomicIsize = AtomicIsize::new(0);

pub fn set_host(h: HWND) {
    HOST.store(h.0 as isize, Ordering::SeqCst);
}

pub fn host() -> HWND {
    HWND(HOST.load(Ordering::SeqCst) as *mut _)
}

pub fn post(msg: u32, w: usize) {
    let h = host();
    if !h.0.is_null() {
        unsafe {
            let _ = PostMessageW(h, msg, WPARAM(w), LPARAM(0));
        }
    }
}

/// Ask the UI thread to repaint (cheap; ignored while hidden).
pub fn redraw() {
    post(WM_HD_REDRAW, 0);
}
