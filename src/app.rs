//! The UI thread: owns the three panels, reacts to triggers/input, and keeps memory near zero
//! while hidden (fonts, pixmaps, images are dropped; background polling sleeps).

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime};

use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::config::{config_path, mtime, Config, State, Task};
use crate::gfx::{Canvas, Color, Fonts};
use crate::live::{self, Live, Shared, WM_HD_HIDE, WM_HD_REDRAW, WM_HD_START_CLOSED, WM_HD_START_OPENED, WM_HD_TOGGLE};
use crate::localsend::{self, Payload};
use crate::panel::{Panel, Side, PANEL_CLASS};
use crate::ui::{self, Action, Ctx, Tab, View};
use crate::{apps, claude, clepsidra, clipboard, devices, media, shellimg, sysinfo, trigger, update, util, wallpaper};

pub const HOST_CLASS: windows::core::PCWSTR = w!("HellDeckHost");
pub const COPYDATA_SEND: usize = 0x4844_0001;

const TIMER_SHUFFLE: usize = 2;
const TIMER_UPDATE: usize = 3;
const TIMER_HIDE: usize = 4;
const TIMER_CLOCK: usize = 5;
const HOTKEY_ID: i32 = 1;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

type Awake = Arc<(Mutex<bool>, Condvar)>;

pub struct App {
    host: HWND,
    cfg: Config,
    cfg_mtime: Option<SystemTime>,
    shared_cfg: Arc<Mutex<Config>>,
    state: State,
    panels: Vec<Panel>,
    visible: bool,
    beside: bool,
    scale: f32,
    fonts: Option<Fonts>,
    live: Shared,
    awake: Awake,
    view: View,
    apps: Vec<apps::App>,
    taskbar_created: u32,
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let r = APP.with(|a| match a.try_borrow_mut() {
        Ok(mut g) => g.as_mut().and_then(|app| app.handle(h, msg, w, l)),
        Err(_) => None,
    });
    match r {
        Some(v) => v,
        None => DefWindowProcW(h, msg, w, l),
    }
}

fn lparam_xy(l: LPARAM) -> (i32, i32) {
    let x = (l.0 & 0xFFFF) as i16 as i32;
    let y = ((l.0 >> 16) & 0xFFFF) as i16 as i32;
    (x, y)
}

fn trim_memory() {
    unsafe {
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn run() {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
        for class in [HOST_CLASS, PANEL_CLASS] {
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: hinst,
                hCursor: cursor,
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassExW(&wc);
        }
        let host = match CreateWindowExW(
            WS_EX_TOOLWINDOW,
            HOST_CLASS,
            w!("HellDeck"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinst,
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                util::log(&format!("host window: {e}"));
                return;
            }
        };
        live::set_host(host);

        let (cfg, cfg_mtime) = Config::load();
        let mut state = State::load();
        if state.localsend_fingerprint.is_empty() {
            state.localsend_fingerprint = localsend::new_fingerprint();
            state.save();
        }
        if state.clepsidra_id.is_empty() {
            state.clepsidra_id = clepsidra::new_client_id();
            state.save();
        }
        let mut panels = Vec::new();
        for side in [Side::Left, Side::Center, Side::Right] {
            match Panel::create(side, hinst) {
                Ok(p) => panels.push(p),
                Err(e) => {
                    util::log(&format!("panel: {e}"));
                    return;
                }
            }
        }
        let live: Shared = Arc::new(Mutex::new(Live::default()));
        let awake: Awake = Arc::new((Mutex::new(false), Condvar::new()));
        let shared_cfg = Arc::new(Mutex::new(cfg.clone()));
        spawn_poller(live.clone(), awake.clone(), shared_cfg.clone(), state.clepsidra_id.clone());
        if cfg.iphone.enabled {
            localsend::start(&cfg.iphone, state.localsend_fingerprint.clone(), live.clone());
        }
        trigger::set_mode(trigger::mode_from(&cfg.trigger.mode));
        trigger::spawn();
        trigger::locate_start_button_async();
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));

        let app = App {
            host,
            cfg,
            cfg_mtime,
            shared_cfg,
            state,
            panels,
            visible: false,
            beside: false,
            scale: 1.0,
            fonts: None,
            live,
            awake,
            view: View::default(),
            apps: Vec::new(),
            taskbar_created,
        };
        app.register_hotkey();
        app.arm_shuffle();
        SetTimer(host, TIMER_UPDATE, 30_000, None); // first check shortly after boot
        APP.with(|a| *a.borrow_mut() = Some(app));
        trim_memory();

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn spawn_poller(live: Shared, awake: Awake, cfg: Arc<Mutex<Config>>, clep_id: String) {
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        let mut med = media::Media::new();
        let mut sys = sysinfo::Sampler::new();
        let mut cl = claude::Reader::default();
        let mut tick: u64 = 0;
        loop {
            {
                let (m, cv) = &*awake;
                let mut vis = m.lock().unwrap();
                if !*vis {
                    tick = 0; // fresh data on every show
                    while !*vis {
                        vis = cv.wait(vis).unwrap();
                    }
                }
            }
            let c = cfg.lock().unwrap().clone();
            let (m, art) = med.poll();
            let s = sys.sample();
            let ctrl = if c.devices.controller && tick % 2 == 0 { Some(devices::controller()) } else { None };
            let head = if c.devices.headset && tick % 30 == 0 { Some(devices::headset(&c.devices)) } else { None };
            let cla = if c.claude.enabled && tick % 30 == 0 { Some(cl.read(&c.claude)) } else { None };
            let dls = if c.clepsidra.enabled && tick % 2 == 0 { Some(clepsidra::poll(&clep_id)) } else { None };
            {
                let mut l = live.lock().unwrap();
                l.media = m;
                if let Some(a) = art {
                    match a {
                        Some(img) => {
                            l.images.insert("art".into(), img);
                        }
                        None => {
                            l.images.remove("art");
                        }
                    }
                }
                l.sys = s;
                if let Some((c, wired)) = ctrl {
                    l.devices.controller = c;
                    l.devices.controller_wired = wired;
                }
                if let Some(h) = head {
                    l.devices.headset = h;
                }
                if let Some(ci) = cla {
                    l.claude = ci;
                }
                if let Some(d) = dls {
                    l.downloads = d;
                }
            }
            live::redraw();
            tick += 1;
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

/// Load icons/thumbnails that aren't cached yet, off the UI thread.
fn spawn_images(live: Shared, jobs: Vec<(String, String, i32, bool)>) {
    if jobs.is_empty() {
        return;
    }
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        for (key, src, px, is_icon) in jobs {
            let img = if is_icon { shellimg::icon(&src, px) } else { shellimg::thumbnail(&src, px) };
            if let Some(img) = img {
                live.lock().unwrap().images.insert(key, img);
                live::redraw();
            }
        }
    });
}

impl App {
    fn register_hotkey(&self) {
        unsafe {
            let _ = UnregisterHotKey(self.host, HOTKEY_ID);
            if let Some((mods, vk)) = trigger::parse_hotkey(&self.cfg.trigger.hotkey) {
                if RegisterHotKey(self.host, HOTKEY_ID, mods, vk).is_err() {
                    util::log(&format!("hotkey {} is taken", self.cfg.trigger.hotkey));
                }
            }
        }
    }

    fn arm_shuffle(&self) {
        unsafe {
            let _ = KillTimer(self.host, TIMER_SHUFFLE);
            let m = self.cfg.wallpapers.shuffle_minutes;
            if m > 0 {
                SetTimer(self.host, TIMER_SHUFFLE, m * 60_000, None);
            }
        }
    }

    fn reload_config_if_changed(&mut self) {
        let m = mtime(&config_path());
        if m == self.cfg_mtime {
            return;
        }
        let (cfg, m) = Config::load();
        self.cfg = cfg;
        self.cfg_mtime = m;
        *self.shared_cfg.lock().unwrap() = self.cfg.clone();
        trigger::set_mode(trigger::mode_from(&self.cfg.trigger.mode));
        localsend::update_config(&self.cfg.iphone);
        if self.cfg.iphone.enabled {
            localsend::start(&self.cfg.iphone, self.state.localsend_fingerprint.clone(), self.live.clone());
        }
        self.register_hotkey();
        self.arm_shuffle();
    }

    fn save_config(&mut self) {
        self.cfg.save();
        self.cfg_mtime = mtime(&config_path());
        *self.shared_cfg.lock().unwrap() = self.cfg.clone();
    }

    fn set_awake(&self, v: bool) {
        let (m, cv) = &*self.awake;
        *m.lock().unwrap() = v;
        cv.notify_all();
    }

    fn work_area(&self) -> (RECT, f32) {
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let mut work = mi.rcWork;
            // Taskbar styles (or auto-hide) can let the work area reach under the taskbar, so never
            // go lower than the top of the bottom taskbar on this monitor or of its Start button.
            let screen = mi.rcMonitor;
            if let Ok(tray) = FindWindowW(w!("Shell_TrayWnd"), None) {
                let mut tr = RECT::default();
                if !tray.0.is_null() && GetWindowRect(tray, &mut tr).is_ok() {
                    let on_this_monitor = tr.left < screen.right && tr.right > screen.left;
                    let at_bottom = tr.bottom >= screen.bottom - 2 && tr.top > screen.top + (screen.bottom - screen.top) / 2;
                    if on_this_monitor && at_bottom {
                        work.bottom = work.bottom.min(tr.top);
                    }
                }
            }
            if let Some(sb) = trigger::start_button() {
                if sb.left >= screen.left && sb.right <= screen.right && sb.top > screen.top + (screen.bottom - screen.top) / 2 {
                    work.bottom = work.bottom.min(sb.top);
                }
            }
            (work, dx as f32 / 96.0)
        }
    }

    fn layout(&mut self, start: Option<RECT>) {
        let (work, dpi) = self.work_area();
        let ww = (work.right - work.left) as f32;
        let wh = (work.bottom - work.top) as f32;
        let mut s = dpi * self.cfg.theme.scale.clamp(0.5, 2.0);
        let total_w = ui::LEFT_W + ui::CENTER_W + ui::RIGHT_W + 2.0 * ui::GAP;
        let total_h = ui::PANEL_H;
        let fit = ((ww - 32.0) / (total_w * s)).min((wh - 24.0) / (total_h * s)).min(1.0);
        s *= fit;
        self.scale = s;
        let ph = (total_h * s).ceil() as i32;
        let acrylic = self.cfg.theme.acrylic;
        let tint = Color::hex(&self.cfg.theme.panel, Color::rgb(18, 22, 31));
        let tint = (tint.0, tint.1, tint.2);
        let r = (ui::RADIUS * s).round() as i32;
        let pw = |w: f32| (w * s).ceil() as i32;
        let gap = (ui::GAP * s).round() as i32;
        match start {
            Some(sr) => {
                let y = (sr.bottom - ph).max(work.top);
                let lx = sr.left - gap - pw(ui::LEFT_W);
                let rx = sr.right + gap;
                self.panels[0].place(lx, y, pw(ui::LEFT_W), ph, r, acrylic, tint);
                self.panels[2].place(rx, y, pw(ui::RIGHT_W), ph, r, acrylic, tint);
            }
            None => {
                let tw = pw(ui::LEFT_W) + pw(ui::CENTER_W) + pw(ui::RIGHT_W) + 2 * gap;
                let x0 = work.left + ((work.right - work.left) - tw) / 2;
                let y = work.bottom - (12.0 * s) as i32 - ph;
                let mut x = x0;
                for (i, w) in [ui::LEFT_W, ui::CENTER_W, ui::RIGHT_W].into_iter().enumerate() {
                    self.panels[i].place(x, y, pw(w), ph, r, acrylic, tint);
                    x += pw(w) + gap;
                }
            }
        }
    }

    fn queue_images(&self) {
        let s = self.scale;
        let icon_px = [48, 64, 96, 128, 256].into_iter().find(|&p| p as f32 >= 44.0 * s).unwrap_or(256);
        let have: Vec<String> = self.live.lock().unwrap().images.keys().cloned().collect();
        let mut jobs = Vec::new();
        for a in &self.apps {
            if let Some(src) = &a.icon_src {
                let key = format!("icon:{src}");
                if !have.contains(&key) {
                    jobs.push((key, src.clone(), icon_px, true));
                }
            }
        }
        if let Some(p) = self.cfg.iphone.wallpaper_path() {
            let key = format!("phonewall:{p}");
            if !have.contains(&key) {
                jobs.push((key, p, (220.0 * s) as i32, false));
            }
        }
        let l = self.live.lock().unwrap();
        let page = self.view.wall_page;
        for p in l.wallpapers.iter().skip(page * 9).take(9).chain(l.recent_photos.iter()) {
            let k = p.to_string_lossy().to_string();
            if !have.contains(&k) {
                jobs.push((k.clone(), k, (180.0 * s) as i32, false));
            }
        }
        drop(l);
        spawn_images(self.live.clone(), jobs);
    }

    fn show(&mut self, start: Option<RECT>) {
        self.reload_config_if_changed();
        if self.fonts.is_none() {
            self.fonts = Fonts::load();
        }
        if self.fonts.is_none() {
            util::log("no system fonts found");
            return;
        }
        self.beside = start.is_some();
        self.layout(start);
        self.apps = apps::resolve(&self.cfg.apps);
        {
            let mut l = self.live.lock().unwrap();
            l.wallpapers = wallpaper::list(&self.cfg.wallpapers.folder);
            l.recent_photos = util::newest_images(&PathBuf::from(util::expand(&self.cfg.iphone.receive_folder)), 4);
            let pages = l.wallpapers.len().div_ceil(9).max(1);
            if self.view.wall_page >= pages {
                self.view.wall_page = 0;
            }
        }
        self.queue_images();
        self.visible = true;
        self.set_awake(true);
        if self.cfg.iphone.enabled {
            localsend::announce();
        }
        for p in self.panels.iter_mut() {
            p.alpha = 0;
        }
        self.render_all();
        // Park every panel at its first animation frame (invisible) before showing it.
        let starts: Vec<(i32, i32)> = (0..self.panels.len()).map(|i| self.anim_offset(i, 0.0)).collect();
        for (i, p) in self.panels.iter_mut().enumerate() {
            p.frame(p.x + starts[i].0, p.y + starts[i].1, 0);
        }
        for p in &self.panels {
            if self.beside && p.side == Side::Center {
                p.hide();
                continue;
            }
            p.show(!self.beside && p.side == Side::Center);
        }
        if !self.beside {
            unsafe {
                let _ = SetForegroundWindow(self.panels[1].hwnd);
            }
        }
        self.animate(true);
        unsafe {
            SetTimer(self.host, TIMER_CLOCK, 1000, None);
        }
    }

    /// Where the panels grow from: the Start button, else the bottom centre of the screen.
    fn anim_origin(&self) -> POINT {
        if let Some(r) = trigger::start_button() {
            return POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
        }
        let (work, _) = self.work_area();
        POINT { x: (work.left + work.right) / 2, y: work.bottom + 24 }
    }

    /// Offset of panel `i` from its resting place at animation progress `k` (0 = start, 1 = rest).
    fn anim_offset(&self, i: usize, k: f32) -> (i32, i32) {
        if self.cfg.theme.animation != "rise" || self.beside {
            return (0, 0);
        }
        let p = &self.panels[i];
        let o = self.anim_origin();
        let (cx, bottom) = (p.x + p.w / 2, p.y + p.h);
        let rest = 1.0 - k;
        // Drawn toward the Start button and down below the taskbar edge, like it pours out of it.
        let dx = (o.x - cx) as f32 * 0.22 * rest;
        let dy = (56.0 * self.scale + (o.y - bottom).max(0) as f32 * 0.35) * rest;
        (dx.round() as i32, dy.round() as i32)
    }

    /// Runs the open/close animation in step with the display refresh (DwmFlush), ~0.25 s.
    fn animate(&mut self, opening: bool) {
        let mode = self.cfg.theme.animation.clone();
        let base = self.cfg.theme.animation_ms.clamp(60, 800) as f32;
        let dur = if opening { base } else { base * 0.6 };
        if mode == "none" {
            if opening {
                for p in self.panels.iter_mut() {
                    p.frame(p.x, p.y, 255);
                }
            }
            return;
        }
        // Centre first, side panels a beat later: reads as one shape unfolding.
        let delay = |side: Side| if side == Side::Center || !opening { 0.0 } else { 40.0 };
        let total = dur + 40.0;
        let t0 = Instant::now();
        loop {
            let ms = t0.elapsed().as_secs_f32() * 1000.0;
            for i in 0..self.panels.len() {
                let side = self.panels[i].side;
                if self.beside && side == Side::Center {
                    continue;
                }
                let t = ((ms - delay(side)) / dur).clamp(0.0, 1.0);
                // ease-out-quint opening (fast start, long soft landing); ease-in-cubic closing
                let k = if opening { 1.0 - (1.0 - t).powi(5) } else { 1.0 - t * t * t };
                let (dx, dy) = self.anim_offset(i, k);
                let alpha = if opening { (t.min(0.6) / 0.6 * 255.0) as u8 } else { (k * 255.0) as u8 };
                let p = &mut self.panels[i];
                p.frame(p.x + dx, p.y + dy, alpha);
            }
            unsafe {
                let _ = DwmFlush();
            }
            if ms >= total {
                break;
            }
        }
        if opening {
            for p in self.panels.iter_mut() {
                p.frame(p.x, p.y, 255);
            }
        }
    }

    fn hide(&mut self) {
        if !self.visible {
            return;
        }
        self.animate(false);
        self.visible = false;
        self.set_awake(false);
        for p in self.panels.iter_mut() {
            p.hide();
            p.hits.clear();
            p.hover = None;
        }
        unsafe {
            let _ = KillTimer(self.host, TIMER_CLOCK);
        }
        self.view.search.clear();
        self.view.cal_offset = 0;
        self.view.tab = None;
        // Give everything back: this is what keeps the idle footprint tiny.
        self.fonts = None;
        {
            let mut l = self.live.lock().unwrap();
            l.images.clear();
            l.images.shrink_to_fit();
        }
        // The Start button can move (taskbar styles, new pinned apps): re-find it while idle.
        trigger::locate_start_button_async();
        trim_memory();
    }

    fn toggle(&mut self, force_show: bool) {
        if self.visible && !force_show {
            self.hide();
        } else if !self.visible {
            self.show(None);
        }
    }

    fn render_all(&mut self) {
        for i in 0..self.panels.len() {
            self.render(i);
        }
    }

    fn render(&mut self, i: usize) {
        if !self.visible {
            return;
        }
        let side = self.panels[i].side;
        if self.beside && side == Side::Center {
            return;
        }
        let Some(fonts) = self.fonts.as_mut() else { return };
        let live = self.live.lock().unwrap();
        let p = &mut self.panels[i];
        let hover = p.hover.and_then(|h| p.hits.get(h)).map(|h| h.action.clone());
        let ctx = Ctx {
            cfg: &self.cfg,
            state: &self.state,
            live: &live,
            view: &self.view,
            apps: &self.apps,
            hover,
            accent: Color::hex(&self.cfg.theme.accent, Color::rgb(79, 156, 255)),
            now: unsafe { GetLocalTime() },
        };
        let w = match side {
            Side::Left => ui::LEFT_W,
            Side::Center => ui::CENTER_W,
            Side::Right => ui::RIGHT_W,
        };
        let Some(mut c) = Canvas::new(w, ui::PANEL_H, self.scale, fonts) else { return };
        let hits = match side {
            Side::Left => ui::draw_left(&mut c, &ctx),
            Side::Center => ui::draw_center(&mut c, &ctx, true),
            Side::Right => ui::draw_right(&mut c, &ctx),
        };
        p.present(&c.pix);
        p.hits = hits;
    }

    fn panel_index(&self, h: HWND) -> Option<usize> {
        self.panels.iter().position(|p| p.hwnd == h)
    }

    fn hit_at(&self, i: usize, l: LPARAM) -> Option<usize> {
        let (x, y) = lparam_xy(l);
        let (lx, ly) = (x as f32 / self.scale, y as f32 / self.scale);
        self.panels[i].hits.iter().position(|h| h.contains(lx, ly))
    }

    fn send_to_phone(&mut self, payload: Payload) {
        if !self.cfg.iphone.enabled {
            return;
        }
        self.live.lock().unwrap().phone_busy = true;
        localsend::announce();
        let live = self.live.clone();
        let alias = self.cfg.iphone.phone_alias.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1200));
            let target = localsend::target_phone(&live.lock().unwrap(), &alias);
            let msg = match target {
                Some(p) => localsend::send(&p, payload),
                None => "No iPhone found — open LocalSend on it (same Wi-Fi)".into(),
            };
            let mut l = live.lock().unwrap();
            l.phone_busy = false;
            l.phone_event = msg;
            drop(l);
            live::redraw();
        });
        live::redraw();
    }

    fn perform(&mut self, a: Action) {
        match a {
            Action::Launch(i) => {
                if let Some(app) = self.apps.get(i) {
                    if apps::launch(app) {
                        self.hide();
                    }
                }
            }
            Action::MediaPrev => media::command(media::Cmd::Prev),
            Action::MediaToggle => {
                media::command(media::Cmd::Toggle);
                if let Some(m) = self.live.lock().unwrap().media.as_mut() {
                    m.playing = !m.playing;
                }
                self.render(0);
            }
            Action::MediaNext => media::command(media::Cmd::Next),
            Action::Wall(idx) => {
                let p = self.live.lock().unwrap().wallpapers.get(idx).cloned();
                if let Some(p) = p {
                    wallpaper::apply(&p, &self.cfg.wallpapers.fit);
                    self.state.current_wallpaper = p.to_string_lossy().to_string();
                    self.state.save();
                    self.render(2);
                }
            }
            Action::WallPrev | Action::WallNext => {
                let n = self.live.lock().unwrap().wallpapers.len().div_ceil(9).max(1);
                self.view.wall_page = if a == Action::WallNext { (self.view.wall_page + 1) % n } else { (self.view.wall_page + n - 1) % n };
                self.queue_images();
                self.render(2);
            }
            Action::WallFolder => {
                self.hide();
                if let Some(dir) = clipboard::pick_folder(self.host) {
                    self.cfg.wallpapers.folder = dir.to_string_lossy().to_string();
                    self.save_config();
                    self.view.wall_page = 0;
                }
                self.show(None);
            }
            Action::WallShuffle => {
                let steps = [0u32, 15, 30, 60, 180];
                let cur = self.cfg.wallpapers.shuffle_minutes;
                let next = steps.iter().position(|&s| s == cur).map(|i| steps[(i + 1) % steps.len()]).unwrap_or(0);
                self.cfg.wallpapers.shuffle_minutes = next;
                self.save_config();
                self.arm_shuffle();
                self.render(2);
            }
            Action::PhoneSend => {
                self.hide();
                let files = clipboard::pick_files(self.host);
                if !files.is_empty() {
                    self.send_to_phone(Payload::Files(files));
                }
            }
            Action::PhoneFolder => {
                let dir = util::expand(&self.cfg.iphone.receive_folder);
                let _ = std::fs::create_dir_all(&dir);
                apps::shell_open(&dir, None);
                self.hide();
            }
            Action::PhoneClipboard => match clipboard::get_text() {
                Some(t) if !t.trim().is_empty() => self.send_to_phone(Payload::Text(t)),
                _ => {
                    self.live.lock().unwrap().phone_event = "Clipboard has no text to send".into();
                    self.render(0);
                }
            },
            Action::OpenFile(p) => {
                apps::shell_open(&p.to_string_lossy(), None);
                self.hide();
            }
            Action::Task(i) => {
                if let Some(t) = self.state.tasks.get_mut(i) {
                    t.done = !t.done;
                }
                // finished tasks drift to the bottom
                self.state.tasks.sort_by_key(|t| t.done);
                self.state.save();
                self.render(2);
            }
            Action::AddTask => {
                self.view.search = "+ ".into();
                self.render(1);
                unsafe {
                    let _ = SetForegroundWindow(self.panels[1].hwnd);
                }
            }
            Action::Settings => {
                let p = config_path();
                if !apps::shell_open(&p.to_string_lossy(), None) {
                    apps::shell_open("notepad.exe", Some(&format!("\"{}\"", p.to_string_lossy())));
                }
                self.hide();
            }
            Action::Update => {
                let info = self.live.lock().unwrap().update.clone();
                if let Some(info) = info {
                    update::install_async(info, self.live.clone());
                }
            }
            Action::CalPrev => {
                self.view.cal_offset -= 1;
                self.render(1);
            }
            Action::CalNext => {
                self.view.cal_offset += 1;
                self.render(1);
            }
            Action::PhoneWallpaper => {
                self.hide();
                let picked = clipboard::pick_files(self.host).into_iter().find(|p| util::is_image(p));
                if let Some(src) = picked {
                    // Keep our own copy, so it still works if the original moves.
                    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "jpg".into());
                    let dest = util::appdata_dir().join(format!("iphone-wallpaper.{ext}"));
                    if std::fs::copy(&src, &dest).is_ok() {
                        self.cfg.iphone.wallpaper = dest.to_string_lossy().to_string();
                        self.save_config();
                        // drop any old cached copy so the new picture loads
                        self.live.lock().unwrap().images.retain(|k, _| !k.starts_with("phonewall:"));
                    }
                }
                self.show(None);
            }
            Action::TabDownloads => {
                self.view.tab = Some(Tab::Downloads);
                self.render(2);
            }
            Action::TabToday => {
                self.view.tab = Some(Tab::Today);
                self.render(2);
            }
            Action::OpenClepsidra => {
                let running = self.live.lock().unwrap().downloads.link != clepsidra::Link::NotRunning;
                if running {
                    clepsidra::show(&self.state.clepsidra_id);
                } else if !apps::shell_open(&util::expand(&self.cfg.clepsidra.path), None) {
                    if let Some(p) = apps::find_by_name("Clepsidra") {
                        apps::shell_open(&p, None);
                    }
                }
                self.hide();
            }
        }
    }

    fn on_enter(&mut self) {
        let q = self.view.search.trim().to_string();
        if let Some(task) = q.strip_prefix('+') {
            let task = task.trim();
            if !task.is_empty() {
                self.state.tasks.insert(0, Task { text: task.to_string(), done: false });
                self.state.save();
            }
            self.view.search.clear();
            self.render(1);
            self.render(2);
            return;
        }
        let first = ui::filtered_apps(&self.apps, &q).first().map(|(i, _)| *i);
        match first {
            Some(i) if !q.is_empty() => self.perform(Action::Launch(i)),
            _ if !q.is_empty() => {
                apps::shell_open(&format!("search-ms:query={q}"), None);
                self.hide();
            }
            _ => {}
        }
    }

    fn shuffle_now(&mut self) {
        let list = wallpaper::list(&self.cfg.wallpapers.folder);
        if list.len() < 2 {
            return;
        }
        let cur = self.state.current_wallpaper.to_lowercase();
        let seed = (util::now_unix() as usize).wrapping_mul(2654435761);
        let mut idx = seed % list.len();
        if list[idx].to_string_lossy().to_lowercase() == cur {
            idx = (idx + 1) % list.len();
        }
        wallpaper::apply(&list[idx], &self.cfg.wallpapers.fit);
        self.state.current_wallpaper = list[idx].to_string_lossy().to_string();
        self.state.save();
    }

    fn handle(&mut self, h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if h == self.host {
            return self.handle_host(msg, w, l);
        }
        let i = self.panel_index(h)?;
        match msg {
            WM_MOUSEACTIVATE if self.panels[i].side != Side::Center => Some(LRESULT(MA_NOACTIVATE as isize)),
            WM_MOUSEMOVE => {
                let hit = self.hit_at(i, l);
                if hit != self.panels[i].hover {
                    self.panels[i].hover = hit;
                    self.render(i);
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
                Some(LRESULT(0))
            }
            0x02A3 /* WM_MOUSELEAVE */ => {
                if self.panels[i].hover.take().is_some() {
                    self.render(i);
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONDOWN if self.beside => {
                // Start may close on this click; act right away.
                if let Some(k) = self.hit_at(i, l) {
                    let a = self.panels[i].hits[k].action.clone();
                    self.perform(a);
                }
                Some(LRESULT(0))
            }
            WM_LBUTTONUP if !self.beside => {
                if let Some(k) = self.hit_at(i, l) {
                    let a = self.panels[i].hits[k].action.clone();
                    self.perform(a);
                }
                Some(LRESULT(0))
            }
            WM_RBUTTONUP => {
                // Right-click a tile: open settings to change its icon/target.
                if let Some(k) = self.hit_at(i, l) {
                    if matches!(self.panels[i].hits[k].action, Action::Launch(_)) {
                        self.perform(Action::Settings);
                    }
                }
                Some(LRESULT(0))
            }
            WM_ACTIVATE => {
                let inactive = (w.0 & 0xFFFF) as u32 == WA_INACTIVE;
                if inactive && self.visible && !self.beside && self.panels[i].side == Side::Center {
                    let other = HWND(l.0 as *mut _);
                    if !self.panels.iter().any(|p| p.hwnd == other) {
                        self.hide();
                    }
                }
                None
            }
            WM_KEYDOWN => {
                match VIRTUAL_KEY(w.0 as u16) {
                    VK_ESCAPE => {
                        if self.view.search.is_empty() {
                            self.hide();
                        } else {
                            self.view.search.clear();
                            self.render(1);
                        }
                    }
                    VK_RETURN => self.on_enter(),
                    VK_BACK => {
                        self.view.search.pop();
                        self.render(1);
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(w.0 as u32) {
                    if !ch.is_control() {
                        self.view.search.push(ch);
                        self.render(1);
                    }
                }
                Some(LRESULT(0))
            }
            WM_DROPFILES => {
                let hdrop = HDROP(w.0 as *mut _);
                let mut files = Vec::new();
                unsafe {
                    let n = DragQueryFileW(hdrop, u32::MAX, None);
                    for k in 0..n {
                        let len = DragQueryFileW(hdrop, k, None) as usize;
                        let mut buf = vec![0u16; len + 1];
                        DragQueryFileW(hdrop, k, Some(&mut buf));
                        files.push(PathBuf::from(util::from_wide_buf(&buf)));
                    }
                    DragFinish(hdrop);
                }
                if !files.is_empty() {
                    self.send_to_phone(Payload::Files(files));
                }
                Some(LRESULT(0))
            }
            _ => None,
        }
    }

    fn handle_host(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_HD_TOGGLE => {
                self.toggle(w.0 == 1);
                Some(LRESULT(0))
            }
            WM_HD_HIDE => {
                self.hide();
                Some(LRESULT(0))
            }
            WM_HD_REDRAW => {
                if self.visible {
                    // new images may have arrived for the current page
                    self.render_all();
                }
                Some(LRESULT(0))
            }
            WM_HD_START_OPENED => {
                unsafe {
                    let _ = KillTimer(self.host, TIMER_HIDE);
                    let mut r = RECT::default();
                    let hw = HWND(w.0 as *mut _);
                    if DwmGetWindowAttribute(hw, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32)
                        .is_err()
                    {
                        let _ = GetWindowRect(hw, &mut r);
                    }
                    if self.visible {
                        self.hide();
                    }
                    self.show(Some(r));
                }
                Some(LRESULT(0))
            }
            WM_HD_START_CLOSED => {
                unsafe {
                    SetTimer(self.host, TIMER_HIDE, 180, None);
                }
                Some(LRESULT(0))
            }
            WM_HOTKEY => {
                self.toggle(false);
                Some(LRESULT(0))
            }
            WM_TIMER => {
                match w.0 {
                    TIMER_CLOCK => {
                        // the clock only needs the centre panel; data panels repaint on poll
                        self.render(1);
                    }
                    TIMER_SHUFFLE => self.shuffle_now(),
                    TIMER_HIDE => unsafe {
                        let _ = KillTimer(self.host, TIMER_HIDE);
                        self.hide();
                    },
                    TIMER_UPDATE => {
                        unsafe {
                            SetTimer(self.host, TIMER_UPDATE, 6 * 3600 * 1000, None);
                        }
                        if self.cfg.updates.check && util::now_unix() - self.state.last_update_check > 20 * 3600 {
                            self.state.last_update_check = util::now_unix();
                            self.state.save();
                            update::check_async(self.cfg.updates.repo.clone(), self.cfg.updates.auto_install, self.live.clone());
                        }
                    }
                    _ => {}
                }
                Some(LRESULT(0))
            }
            WM_COPYDATA => {
                let cds = unsafe { &*(l.0 as *const COPYDATASTRUCT) };
                if cds.dwData == COPYDATA_SEND && !cds.lpData.is_null() {
                    let words = unsafe { std::slice::from_raw_parts(cds.lpData as *const u16, cds.cbData as usize / 2) };
                    let text = util::from_wide_buf(words);
                    let files: Vec<PathBuf> = text.split('\n').filter(|s| !s.is_empty()).map(PathBuf::from).collect();
                    if !files.is_empty() {
                        self.send_to_phone(Payload::Files(files));
                    }
                }
                Some(LRESULT(1))
            }
            WM_CLOSE => {
                unsafe { PostQuitMessage(0) };
                Some(LRESULT(0))
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DPICHANGED => {
                trigger::locate_start_button_async();
                None
            }
            m if m == self.taskbar_created && m != 0 => {
                // Explorer restarted: the Start button may have moved.
                trigger::locate_start_button_async();
                Some(LRESULT(0))
            }
            _ => None,
        }
    }
}
