//! Layout and drawing of the three panels. Pure function of (config, live data, view state):
//! each draw returns the clickable regions it produced.

use std::path::PathBuf;

use tiny_skia::{Stroke, StrokeDash, Transform};
use windows::Win32::Foundation::SYSTEMTIME;

use crate::apps::App;
use crate::config::{Config, State};
use crate::gfx::{ic, rrect_path, Canvas, Color, Face};
use crate::live::Live;
use crate::util;

pub const LEFT_W: f32 = 400.0;
pub const CENTER_W: f32 = 624.0;
pub const RIGHT_W: f32 = 412.0;
pub const PANEL_H: f32 = 774.0;
pub const GAP: f32 = 28.0;
pub const RADIUS: f32 = 16.0;

const TEXT: Color = Color::rgb(232, 236, 243);
const MUTED: Color = Color::rgb(163, 172, 187);
const DIM: Color = Color::rgb(107, 115, 131);
const CARD: Color = Color(255, 255, 255, 12);
const CARD_HI: Color = Color(255, 255, 255, 22);
const BORDER: Color = Color(255, 255, 255, 21);
const TRACK: Color = Color(255, 255, 255, 26);
const GREEN: Color = Color::rgb(95, 224, 160);
const PURPLE: Color = Color::rgb(201, 162, 255);
const CORAL: Color = Color::rgb(255, 138, 143);
const CLAUDE: Color = Color::rgb(232, 137, 95);

const TILE_TINTS: [Color; 8] = [
    Color::rgb(88, 188, 255),
    Color::rgb(250, 204, 92),
    Color::rgb(255, 107, 74),
    Color::rgb(255, 170, 90),
    Color::rgb(255, 92, 150),
    Color::rgb(95, 224, 160),
    Color::rgb(255, 138, 143),
    Color::rgb(232, 137, 95),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Launch(usize),
    MediaPrev,
    MediaToggle,
    MediaNext,
    Wall(usize),
    WallPrev,
    WallNext,
    WallFolder,
    WallShuffle,
    PhoneSend,
    PhoneFolder,
    PhoneClipboard,
    OpenFile(PathBuf),
    Task(usize),
    AddTask,
    Settings,
    Update,
    CalPrev,
    CalNext,
    TabDownloads,
    TabToday,
    OpenClepsidra,
    PhoneWallpaper,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: Action,
}

impl Hit {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Downloads,
    Today,
}

#[derive(Default)]
pub struct View {
    pub wall_page: usize,
    pub cal_offset: i32,
    pub search: String,
    /// None = pick automatically (Downloads while something is downloading).
    pub tab: Option<Tab>,
}

pub struct Ctx<'a> {
    pub cfg: &'a Config,
    pub state: &'a State,
    pub live: &'a Live,
    pub view: &'a View,
    pub apps: &'a [App],
    pub hover: Option<Action>,
    pub accent: Color,
    pub now: SYSTEMTIME,
}

struct Out {
    hits: Vec<Hit>,
}

impl Out {
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, a: Action) {
        self.hits.push(Hit { x, y, w, h, action: a });
    }
}

fn hovered(ctx: &Ctx, a: &Action) -> bool {
    ctx.hover.as_ref() == Some(a)
}

/// Panel background drawn under everything (sits on top of DWM acrylic).
pub fn background(c: &mut Canvas, w: f32, cfg: &Config) {
    let base = Color::hex(&cfg.theme.panel, Color::rgb(18, 22, 31));
    let alpha = if cfg.theme.acrylic { cfg.theme.panel_alpha } else { cfg.theme.panel_alpha.max(0.94) };
    c.rrect(0.0, 0.0, w, PANEL_H, RADIUS, base.a(alpha));
    c.rrect_stroke(0.0, 0.0, w, PANEL_H, RADIUS, 1.0, Color(255, 255, 255, 24));
}

fn button(c: &mut Canvas, o: &mut Out, ctx: &Ctx, x: f32, y: f32, w: f32, h: f32, label: &str, a: Action) {
    let fill = if hovered(ctx, &a) { Color(255, 255, 255, 30) } else { Color(255, 255, 255, 15) };
    c.card(x, y, w, h, 9.0, fill, Color(255, 255, 255, 26));
    let tw = c.measure(label, 12.0, Face::Semibold);
    c.text(x + (w - tw) / 2.0, y + (h - 16.0) / 2.0, label, 12.0, Face::Semibold, TEXT);
    o.hit(x, y, w, h, a);
}

fn icon_button(c: &mut Canvas, o: &mut Out, ctx: &Ctx, x: f32, y: f32, w: f32, h: f32, glyph: char, a: Action) {
    let fill = if hovered(ctx, &a) { Color(255, 255, 255, 34) } else { Color(255, 255, 255, 15) };
    c.card(x, y, w, h, 9.0, fill, Color(255, 255, 255, 26));
    c.icon(x + w / 2.0, y + h / 2.0, glyph, 14.0, TEXT);
    o.hit(x, y, w, h, a);
}

fn pill(c: &mut Canvas, x: f32, y: f32, text: &str, color: Color) -> f32 {
    let w = c.measure(text, 11.0, Face::Semibold) + 18.0;
    c.card(x, y, w, 21.0, 10.5, color.a(0.13), color.a(0.38));
    c.text(x + 9.0, y + 3.0, text, 11.0, Face::Semibold, color);
    w
}

fn pill_right(c: &mut Canvas, rx: f32, y: f32, text: &str, color: Color) {
    let w = c.measure(text, 11.0, Face::Semibold) + 18.0;
    pill(c, rx - w, y, text, color);
}

// ───────────────────────────── left ─────────────────────────────

pub fn draw_left(c: &mut Canvas, ctx: &Ctx) -> Vec<Hit> {
    let mut o = Out { hits: Vec::new() };
    background(c, LEFT_W, ctx.cfg);
    let mut y = 14.0;
    if ctx.cfg.iphone.enabled {
        y = phone_card(c, &mut o, ctx, y) + 12.0;
    }
    y = devices_row(c, ctx, y) + 12.0;
    y = media_card(c, &mut o, ctx, y) + 12.0;
    system_card(c, ctx, y);
    o.hits
}

fn phone_card(c: &mut Canvas, o: &mut Out, ctx: &Ctx, y: f32) -> f32 {
    let (x, w, h) = (14.0, 372.0, 262.0);
    c.card(x, y, w, h, 12.0, CARD, BORDER);
    let phone = crate::localsend::target_phone(ctx.live, &ctx.cfg.iphone.phone_alias);

    // iPhone 14, lock screen: wallpaper, notch, date + clock (19.5:9 like the real thing)
    let (px, py, pw, ph) = (25.0, y + 10.0, 48.0, 100.0);
    let a = Action::PhoneWallpaper;
    c.rrect(px, py, pw, ph, 12.0, Color::rgb(10, 12, 18)); // bezel
    let (sx, sy, sw, sh) = (px + 2.5, py + 2.5, pw - 5.0, ph - 5.0);
    let wall = ctx.cfg.iphone.wallpaper_path().and_then(|p| ctx.live.images.get(&format!("phonewall:{p}")));
    match wall {
        Some(img) => {
            c.image_cover(img, sx, sy, sw, sh, 9.5);
            // soft shade at the top so the clock stays readable on bright wallpapers
            for i in 0..10 {
                let k = 1.0 - i as f32 / 10.0;
                c.rrect(sx, sy + i as f32 * 3.0, sw, 3.0, 0.0, Color(0, 0, 0, (60.0 * k * k) as u8));
            }
        }
        None => {
            c.rrect(sx, sy, sw, sh, 9.5, Color::rgb(27, 34, 52));
        }
    }
    c.rrect_stroke(px, py, pw, ph, 12.0, 1.5, Color::rgb(74, 82, 99));
    // notch (iPhone 14 has a notch, not the Dynamic Island)
    c.rrect(px + pw / 2.0 - 9.0, sy - 0.5, 18.0, 5.5, 2.5, Color::rgb(10, 12, 18));
    let t = &ctx.now;
    const WD: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    let wd = util::weekday_mon0(t.wYear as i64, t.wMonth as i64, t.wDay as i64) as usize;
    let date = format!("{} {}", WD[wd], t.wDay);
    let clock = format!("{}:{:02}", t.wHour, t.wMinute);
    let cxm = px + pw / 2.0;
    for (dx, dy) in [(0.6, 0.8)] {
        c.text_center(cxm + dx, py + 12.0 + dy, &date, 5.5, Face::Semibold, Color(0, 0, 0, 90));
        c.text_center(cxm + dx, py + 18.0 + dy, &clock, 15.0, Face::Semibold, Color(0, 0, 0, 90));
    }
    c.text_center(cxm, py + 12.0, &date, 5.5, Face::Semibold, Color(255, 255, 255, 230));
    c.text_center(cxm, py + 18.0, &clock, 15.0, Face::Semibold, Color::rgb(255, 255, 255));
    // home indicator + link dot
    c.rrect(cxm - 9.0, py + ph - 7.0, 18.0, 2.0, 1.0, Color(255, 255, 255, 200));
    c.circle(px + pw - 7.0, py + 8.0, 2.2, if phone.is_some() { GREEN } else { Color(255, 255, 255, 70) });
    if wall.is_none() {
        c.text_center(cxm, py + 58.0, "click to", 6.5, Face::Regular, MUTED);
        c.text_center(cxm, py + 67.0, "set wallpaper", 6.5, Face::Regular, MUTED);
    }
    if hovered(ctx, &a) {
        c.rrect_stroke(px - 2.0, py - 2.0, pw + 4.0, ph + 4.0, 14.0, 1.5, ctx.accent.a(0.7));
    }
    o.hit(px, py, pw, ph, a);

    let cx = 84.0;
    let name = if ctx.cfg.iphone.display_name.trim().is_empty() { "iPhone".to_string() } else { ctx.cfg.iphone.display_name.clone() };
    c.text_fit(cx, y + 12.0, &name, 17.0, Face::Semibold, TEXT, 200.0);
    if phone.is_some() {
        pill_right(c, x + w - 12.0, y + 13.0, "Ready", GREEN);
    } else {
        pill_right(c, x + w - 12.0, y + 13.0, "Offline", MUTED);
    }
    let sub = if phone.is_some() { "Same Wi-Fi · LocalSend".to_string() } else { "Open LocalSend on your iPhone".to_string() };
    c.text_fit(cx, y + 38.0, &sub, 12.0, Face::Regular, MUTED, 290.0);
    let bw = (w - (cx - x) - 12.0 - 12.0) / 3.0;
    let by = y + 64.0;
    button(c, o, ctx, cx, by, bw, 34.0, "Send files", Action::PhoneSend);
    button(c, o, ctx, cx + bw + 6.0, by, bw, 34.0, "Photos", Action::PhoneFolder);
    button(c, o, ctx, cx + 2.0 * (bw + 6.0), by, bw, 34.0, "Clipboard", Action::PhoneClipboard);

    // drop zone (dashed)
    let (dx, dy, dw, dh) = (x + 12.0, y + 112.0, w - 24.0, 52.0);
    let accent = ctx.accent;
    c.rrect(dx, dy, dw, dh, 10.0, accent.a(if hovered(ctx, &Action::PhoneSend) { 0.12 } else { 0.06 }));
    if let Some(p) = rrect_path(dx * c.s + 1.0, dy * c.s + 1.0, dw * c.s - 2.0, dh * c.s - 2.0, 10.0 * c.s) {
        let mut paint = tiny_skia::Paint::default();
        let ac = accent.a(0.55);
        paint.set_color_rgba8(ac.0, ac.1, ac.2, ac.3);
        paint.anti_alias = true;
        let st = Stroke { width: 1.5 * c.s, dash: StrokeDash::new(vec![6.0 * c.s, 4.0 * c.s], 0.0), ..Stroke::default() };
        c.pix.stroke_path(&p, &paint, &st, Transform::identity(), None);
    }
    c.icon(dx + 22.0, dy + dh / 2.0, ic::DOWNLOAD, 18.0, accent);
    c.text(dx + 42.0, dy + 9.0, "Drop files here to send to iPhone", 13.0, Face::Semibold, TEXT);
    let ev = if ctx.live.phone_busy {
        "Sending…".to_string()
    } else if ctx.live.phone_event.is_empty() {
        "Or right-click any file › Send to › iPhone".to_string()
    } else {
        ctx.live.phone_event.clone()
    };
    c.text_fit(dx + 42.0, dy + 28.0, &ev, 11.0, Face::Regular, MUTED, dw - 54.0);
    o.hit(dx, dy, dw, dh, Action::PhoneSend);

    // recent photos
    c.text(x + 12.0, y + 176.0, "RECENT FROM IPHONE", 10.5, Face::Semibold, MUTED);
    let tw = (w - 24.0 - 4.0 * 6.0) / 5.0;
    let ty = y + 196.0;
    for i in 0..5 {
        let tx = x + 12.0 + i as f32 * (tw + 6.0);
        if i < 4 {
            if let Some(p) = ctx.live.recent_photos.get(i) {
                let key = p.to_string_lossy().to_string();
                if let Some(img) = ctx.live.images.get(&key) {
                    c.image_cover(img, tx, ty, tw, 56.0, 7.0);
                } else {
                    c.rrect(tx, ty, tw, 56.0, 7.0, CARD_HI);
                }
                o.hit(tx, ty, tw, 56.0, Action::OpenFile(p.clone()));
                continue;
            }
            c.rrect(tx, ty, tw, 56.0, 7.0, Color(255, 255, 255, 8));
        } else {
            let a = Action::PhoneFolder;
            c.rrect(tx, ty, tw, 56.0, 7.0, if hovered(ctx, &a) { CARD_HI } else { Color(255, 255, 255, 14) });
            c.icon(tx + tw / 2.0, ty + 28.0, ic::FOLDER, 16.0, MUTED);
            o.hit(tx, ty, tw, 56.0, a);
        }
    }
    y + h
}

fn device_tile(c: &mut Canvas, x: f32, y: f32, w: f32, glyph: char, color: Color, value: &str, pct: Option<u8>, label: &str, active: bool) {
    c.card(x, y, w, 94.0, 12.0, if active { CARD } else { Color(255, 255, 255, 7) }, BORDER);
    c.icon(x + w / 2.0, y + 22.0, glyph, 22.0, if active { color } else { DIM });
    c.text_center(x + w / 2.0, y + 38.0, value, if pct.is_some() { 16.0 } else { 13.0 }, Face::Semibold, if active { TEXT } else { MUTED });
    if let Some(p) = pct {
        c.bar(x + 10.0, y + 63.0, w - 20.0, 3.0, p as f32 / 100.0, color, TRACK);
    }
    let lw = w - 8.0;
    let tw = c.measure(label, 10.0, Face::Regular).min(lw);
    c.text_fit(x + (w - tw) / 2.0, y + 72.0, label, 10.0, Face::Regular, MUTED, lw);
}

fn devices_row(c: &mut Canvas, ctx: &Ctx, y: f32) -> f32 {
    let d = &ctx.live.devices;
    let cfg = &ctx.cfg.devices;
    let mut tiles: Vec<(char, Color, String, Option<u8>, String, bool)> = Vec::new();
    if cfg.controller {
        let (v, p, on) = match d.controller {
            None => ("Off".to_string(), None, false),
            Some(None) => (if d.controller_wired { "Wired".into() } else { "On".into() }, None, true),
            Some(Some(p)) => (format!("{p}%"), Some(p), true),
        };
        tiles.push((ic::GAMEPAD, PURPLE, v, p, cfg.controller_name.clone(), on));
    }
    if cfg.headset {
        let (v, p, on) = match d.headset {
            None => ("Off".to_string(), None, false),
            Some(None) => ("On".into(), None, true),
            Some(Some(p)) => (format!("{p}%"), Some(p), true),
        };
        tiles.push((ic::HEADSET, GREEN, v, p, cfg.headset_name.clone(), on));
    }
    for name in &cfg.wired {
        let glyph = if name.to_lowercase().contains("mouse") { ic::MOUSE } else if name.to_lowercase().contains("key") { ic::KEYBOARD } else { ic::PLUG };
        tiles.push((glyph, MUTED, "Wired".into(), None, name.clone(), true));
    }
    tiles.truncate(4);
    if tiles.is_empty() {
        return y - 12.0;
    }
    let n = tiles.len() as f32;
    let tw = (372.0 - (n - 1.0) * 8.0) / n;
    for (i, (g, col, v, p, label, on)) in tiles.iter().enumerate() {
        device_tile(c, 14.0 + i as f32 * (tw + 8.0), y, tw, *g, *col, v, *p, label, *on);
    }
    y + 94.0
}

fn media_card(c: &mut Canvas, o: &mut Out, ctx: &Ctx, y: f32) -> f32 {
    let (x, w, h) = (14.0, 372.0, 146.0);
    c.card(x, y, w, h, 12.0, CARD, BORDER);
    let m = ctx.live.media.as_ref();
    let (ax, ay) = (x + 12.0, y + 12.0);
    if let (Some(_), Some(img)) = (m, ctx.live.images.get("art")) {
        c.image_cover(img, ax, ay, 54.0, 54.0, 9.0);
    } else {
        c.rrect(ax, ay, 54.0, 54.0, 9.0, CORAL.a(0.18));
        c.icon(ax + 27.0, ay + 27.0, '\u{E8D6}', 20.0, CORAL);
    }
    let tx = ax + 66.0;
    match m {
        Some(m) => {
            let pw = c.measure(&m.app, 11.0, Face::Semibold) + 18.0;
            c.text_fit(tx, ay + 4.0, &m.title, 15.0, Face::Semibold, TEXT, w - 90.0 - pw - 8.0);
            pill_right(c, x + w - 12.0, ay + 4.0, &m.app, CORAL);
            c.text_fit(tx, ay + 29.0, &m.artist, 12.0, Face::Regular, MUTED, w - 90.0);
            let py = y + 82.0;
            c.text(x + 12.0, py - 6.0, &util::fmt_time(m.pos), 11.0, Face::Regular, MUTED);
            c.text_right(x + w - 12.0, py - 6.0, &util::fmt_time(m.dur), 11.0, Face::Regular, MUTED);
            let frac = if m.dur > 0 { m.pos as f32 / m.dur as f32 } else { 0.0 };
            c.bar(x + 46.0, py, w - 92.0, 4.0, frac, CORAL, TRACK);
        }
        None => {
            c.text(tx, ay + 6.0, "Nothing playing", 15.0, Face::Semibold, MUTED);
            c.text(tx, ay + 29.0, "Any app that uses media keys shows up here", 12.0, Face::Regular, DIM);
        }
    }
    let by = y + 98.0;
    let mid = x + w / 2.0;
    icon_button(c, o, ctx, mid - 28.0 - 10.0 - 44.0, by, 44.0, 36.0, ic::PREV, Action::MediaPrev);
    let playing = m.map(|m| m.playing).unwrap_or(false);
    icon_button(c, o, ctx, mid - 28.0, by, 56.0, 36.0, if playing { ic::PAUSE } else { ic::PLAY }, Action::MediaToggle);
    icon_button(c, o, ctx, mid + 28.0 + 10.0, by, 44.0, 36.0, ic::NEXT, Action::MediaNext);
    y + h
}

fn system_card(c: &mut Canvas, ctx: &Ctx, y: f32) {
    let (x, w, h) = (14.0, 372.0, 82.0);
    c.card(x, y, w, h, 12.0, CARD, BORDER);
    let s = &ctx.live.sys;
    let cols: [(String, Option<f32>); 3] = [
        ("CPU".into(), Some(s.cpu)),
        ("GPU".into(), s.gpu),
        (format!("RAM · {:.1} GB", s.ram_used_gb), Some(s.ram)),
    ];
    let cw = (w - 24.0 - 28.0) / 3.0;
    for (i, (label, v)) in cols.iter().enumerate() {
        let cx = x + 12.0 + i as f32 * (cw + 14.0);
        c.text_fit(cx, y + 12.0, label, 12.0, Face::Regular, MUTED, cw);
        let txt = v.map(|v| format!("{:.0}%", v)).unwrap_or_else(|| "—".into());
        c.text(cx, y + 30.0, &txt, 22.0, Face::Semibold, TEXT);
        c.bar(cx, y + 66.0, cw, 3.0, v.unwrap_or(0.0) / 100.0, ctx.accent, TRACK);
    }
}

// ───────────────────────────── center ─────────────────────────────

const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PT: [&str; 12] = ["Janeiro", "Fevereiro", "Março", "Abril", "Maio", "Junho", "Julho", "Agosto", "Setembro", "Outubro", "Novembro", "Dezembro"];
const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PT: [&str; 7] = ["Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado", "Domingo"];
const WD_EN: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
const WD_PT: [&str; 7] = ["Se", "Te", "Qa", "Qi", "Sx", "Sá", "Do"];

pub fn filtered_apps<'a>(apps: &'a [App], search: &str) -> Vec<(usize, &'a App)> {
    let q = search.trim().to_lowercase();
    apps.iter().enumerate().filter(|(_, a)| q.is_empty() || q.starts_with('+') || a.name.to_lowercase().contains(&q)).collect()
}

pub fn draw_center(c: &mut Canvas, ctx: &Ctx, focused: bool) -> Vec<Hit> {
    let mut o = Out { hits: Vec::new() };
    background(c, CENTER_W, ctx.cfg);
    let pt = ctx.cfg.language.starts_with("pt");

    // search
    let (sx, sy, sw, sh) = (22.0, 18.0, CENTER_W - 44.0, 42.0);
    c.card(sx, sy, sw, sh, 21.0, Color(255, 255, 255, 13), Color(255, 255, 255, 26));
    c.icon(sx + 22.0, sy + sh / 2.0, ic::SEARCH, 14.0, MUTED);
    if ctx.view.search.is_empty() {
        let ph = if pt { "Pesquisar apps — ou digite + para criar uma tarefa" } else { "Search your apps — or type + to add a task" };
        c.text(sx + 42.0, sy + 11.0, ph, 14.0, Face::Regular, DIM);
    } else {
        let w = c.text_fit(sx + 42.0, sy + 11.0, &ctx.view.search, 14.0, Face::Regular, TEXT, sw - 60.0);
        if focused {
            c.rrect(sx + 43.0 + w, sy + 11.0, 1.5, 20.0, 0.5, ctx.accent);
        }
    }

    // header row
    let hy = sy + sh + 20.0;
    c.text(22.0, hy, if pt { "Fixados" } else { "Pinned" }, 14.0, Face::Semibold, TEXT);
    let gear = Action::Settings;
    let gx = CENTER_W - 22.0 - 30.0;
    c.rrect(gx, hy - 6.0, 30.0, 30.0, 8.0, if hovered(ctx, &gear) { CARD_HI } else { Color(0, 0, 0, 0) });
    c.icon(gx + 15.0, hy + 9.0, ic::SETTINGS, 14.0, MUTED);
    o.hit(gx, hy - 6.0, 30.0, 30.0, gear);
    if let Some(u) = &ctx.live.update {
        let label = format!("Update {} available", u.version);
        let w = c.measure(&label, 11.0, Face::Semibold) + 18.0;
        let ux = gx - 10.0 - w;
        pill(c, ux, hy - 2.0, &label, ctx.accent);
        o.hit(ux, hy - 2.0, w, 21.0, Action::Update);
    } else if !ctx.live.update_status.is_empty() {
        let w = c.measure(&ctx.live.update_status, 11.0, Face::Regular);
        c.text(gx - 10.0 - w, hy + 1.0, &ctx.live.update_status, 11.0, Face::Regular, MUTED);
    }

    // grid
    let clock_top = PANEL_H - 18.0 - 252.0;
    let gy = hy + 30.0;
    let cols = 4.0;
    let gap = 12.0;
    let tw = (CENTER_W - 44.0 - gap * (cols - 1.0)) / cols;
    let th = 118.0;
    let max_rows = ((clock_top - 16.0 - gy + gap) / (th + gap)).floor().max(1.0) as usize;
    let list = filtered_apps(ctx.apps, &ctx.view.search);
    if list.is_empty() && !ctx.view.search.trim().starts_with('+') {
        let msg = if pt { "Nenhum app encontrado — Enter pesquisa no Windows" } else { "No pinned app matches — Enter searches Windows" };
        c.text(22.0, gy + 10.0, msg, 13.0, Face::Regular, MUTED);
    }
    for (k, (idx, app)) in list.iter().take(max_rows * 4).enumerate() {
        let (col, row) = ((k % 4) as f32, (k / 4) as f32);
        let (x, y) = (22.0 + col * (tw + gap), gy + row * (th + gap));
        let tint = app.color.as_deref().map(|h| Color::hex(h, TILE_TINTS[idx % 8])).unwrap_or(TILE_TINTS[idx % 8]);
        let a = Action::Launch(*idx);
        let hov = hovered(ctx, &a) || (!ctx.view.search.is_empty() && k == 0);
        c.card(x, y, tw, th, 14.0, tint.a(if hov { 0.22 } else { 0.11 }), tint.a(if hov { 0.6 } else { 0.35 }));
        let key = format!("icon:{}", app.icon_src.clone().unwrap_or_default());
        if let Some(img) = ctx.live.images.get(&key) {
            c.image_fit(img, x + tw / 2.0 - 22.0, y + 22.0, 44.0, 44.0);
        } else {
            c.icon(x + tw / 2.0, y + 44.0, ic::APP, 30.0, tint);
        }
        let color = if app.target.is_some() { TEXT } else { MUTED };
        let nw = c.measure(&app.name, 13.0, Face::Regular).min(tw - 12.0);
        c.text_fit(x + (tw - nw) / 2.0, y + 80.0, &app.name, 13.0, Face::Regular, color, tw - 12.0);
        if app.target.is_none() {
            c.text_center(x + tw / 2.0, y + 98.0, "not found", 10.0, Face::Regular, DIM);
        }
        o.hit(x, y, tw, th, a);
    }

    // clock + calendar
    c.rrect(22.0, clock_top, CENTER_W - 44.0, 1.0, 0.0, Color(255, 255, 255, 18));
    let t = &ctx.now;
    let (yy, mm, dd) = (t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    let hour = if ctx.cfg.clock_24h { t.wHour as i64 } else { ((t.wHour as i64 + 11) % 12) + 1 };
    let time = format!("{:02}:{:02}", hour, t.wMinute);
    c.text(18.0, clock_top + 40.0, &time, 96.0, Face::Light, TEXT);
    let wd = util::weekday_mon0(yy, mm, dd) as usize;
    let date = if pt {
        format!("{} · {} de {}", DAYS_PT[wd], dd, MONTHS_PT[(mm - 1) as usize].to_lowercase())
    } else {
        format!("{} · {} {}", DAYS_EN[wd], &MONTHS_EN[(mm - 1) as usize][..3], dd)
    };
    c.text(24.0, clock_top + 168.0, &date, 16.0, Face::Semibold, ctx.accent);
    let doy = util::days_from_civil(yy, mm, dd) - util::days_from_civil(yy, 1, 1);
    let week = ((doy - wd as i64 + 10) / 7).max(1);
    let left = util::days_in_month(yy, mm) - dd;
    let sub = if pt { format!("Semana {week} · faltam {left} dias no mês") } else { format!("Week {week} · {left} days left this month") };
    c.text(24.0, clock_top + 196.0, &sub, 13.0, Face::Regular, MUTED);

    // calendar
    let mut cm = mm - 1 + ctx.view.cal_offset as i64;
    let cy_ = yy + cm.div_euclid(12);
    cm = cm.rem_euclid(12) + 1;
    let cal_w = 264.0;
    let cx0 = CENTER_W - 22.0 - cal_w;
    let ty = clock_top + 22.0;
    let title = format!("{} {}", if pt { MONTHS_PT[(cm - 1) as usize] } else { MONTHS_EN[(cm - 1) as usize] }, cy_);
    c.text(cx0, ty, &title, 14.0, Face::Semibold, TEXT);
    for (i, (g, a)) in [(ic::LEFT, Action::CalPrev), (ic::RIGHT, Action::CalNext)].into_iter().enumerate() {
        let bx = cx0 + cal_w - 56.0 + i as f32 * 28.0;
        c.rrect(bx, ty - 4.0, 26.0, 26.0, 7.0, if hovered(ctx, &a) { CARD_HI } else { Color(0, 0, 0, 0) });
        c.icon(bx + 13.0, ty + 9.0, g, 11.0, MUTED);
        o.hit(bx, ty - 4.0, 26.0, 26.0, a);
    }
    let cw = cal_w / 7.0;
    let wds = if pt { WD_PT } else { WD_EN };
    for (i, d) in wds.iter().enumerate() {
        c.text_center(cx0 + cw * (i as f32 + 0.5), ty + 30.0, d, 11.0, Face::Regular, MUTED);
    }
    let first = util::weekday_mon0(cy_, cm, 1);
    let dim_ = util::days_in_month(cy_, cm);
    let prev_dim = if cm == 1 { 31 } else { util::days_in_month(cy_, cm - 1) };
    for cell in 0..42 {
        let (col, row) = ((cell % 7) as f32, (cell / 7) as f32);
        let (x, y) = (cx0 + col * cw, ty + 52.0 + row * 30.0);
        let n = cell as i64 - first + 1;
        let (label, color, today) = if n < 1 {
            ((prev_dim + n).to_string(), DIM, false)
        } else if n > dim_ {
            ((n - dim_).to_string(), DIM, false)
        } else {
            (n.to_string(), Color::rgb(213, 219, 229), n == dd && cm == mm && cy_ == yy)
        };
        if today {
            c.rrect(x + 2.0, y, cw - 4.0, 27.0, 7.0, ctx.accent);
            c.text_center(x + cw / 2.0, y + 5.0, &label, 12.0, Face::Semibold, Color::rgb(255, 255, 255));
        } else {
            c.text_center(x + cw / 2.0, y + 5.0, &label, 12.0, Face::Regular, color);
        }
    }
    o.hits
}

// ───────────────────────────── right ─────────────────────────────

pub fn draw_right(c: &mut Canvas, ctx: &Ctx) -> Vec<Hit> {
    let mut o = Out { hits: Vec::new() };
    background(c, RIGHT_W, ctx.cfg);
    let mut y = 14.0;
    if ctx.cfg.claude.enabled {
        y = claude_card(c, ctx, y) + 12.0;
    }
    y = wallpaper_card(c, &mut o, ctx, y) + 12.0;
    bottom_card(c, &mut o, ctx, y);
    o.hits
}

/// Which tab the bottom-right card shows.
pub fn current_tab(ctx: &Ctx) -> Tab {
    if !ctx.cfg.clepsidra.enabled {
        return Tab::Today;
    }
    if let Some(t) = ctx.view.tab {
        return t;
    }
    let d = &ctx.live.downloads;
    let active = d.items.iter().any(|t| matches!(t.state.as_str(), "dl" | "ext" | "wait"));
    if active || ctx.state.tasks.is_empty() {
        Tab::Downloads
    } else {
        Tab::Today
    }
}

fn bottom_card(c: &mut Canvas, o: &mut Out, ctx: &Ctx, y: f32) {
    let (x, w) = (14.0, RIGHT_W - 28.0);
    let h = PANEL_H - 14.0 - y;
    if h < 80.0 {
        return;
    }
    c.card(x, y, w, h, 12.0, CARD, BORDER);
    let pt = ctx.cfg.language.starts_with("pt");
    let tab = current_tab(ctx);
    // tabs
    let mut tx = x + 14.0;
    let tabs: Vec<(Tab, &str, Action)> = if ctx.cfg.clepsidra.enabled {
        vec![(Tab::Downloads, "Downloads", Action::TabDownloads), (Tab::Today, if pt { "Hoje" } else { "Today" }, Action::TabToday)]
    } else {
        vec![(Tab::Today, if pt { "Hoje" } else { "Today" }, Action::TabToday)]
    };
    for (t, label, a) in tabs {
        let on = t == tab;
        let tw = c.measure(label, 15.0, Face::Semibold);
        let col = if on { TEXT } else if hovered(ctx, &a) { Color::rgb(196, 203, 214) } else { DIM };
        c.text(tx, y + 12.0, label, 15.0, Face::Semibold, col);
        if on {
            c.rrect(tx, y + 35.0, tw, 2.0, 1.0, ctx.accent);
        }
        o.hit(tx - 4.0, y + 6.0, tw + 8.0, 34.0, a);
        tx += tw + 18.0;
    }
    match tab {
        Tab::Downloads => downloads_body(c, o, ctx, x, y, w, h),
        Tab::Today => tasks_body(c, o, ctx, x, y, w, h),
    }
}

fn state_color(state: &str, accent: Color) -> Color {
    match state {
        "dl" => accent,
        "ext" => PURPLE,
        "wait" => Color::rgb(250, 204, 92),
        "err" => Color::rgb(255, 110, 110),
        "done" | "seed" => GREEN,
        _ => MUTED,
    }
}

fn downloads_body(c: &mut Canvas, o: &mut Out, ctx: &Ctx, x: f32, y: f32, w: f32, h: f32) {
    use crate::clepsidra::{fmt_bytes, fmt_eta, Link};
    let d = &ctx.live.downloads;
    let pt = ctx.cfg.language.starts_with("pt");
    if d.link == Link::Ok && d.down > 0 {
        let sp = format!("{}/s", fmt_bytes(d.down));
        let sw = c.measure(&sp, 12.0, Face::Semibold);
        c.text(x + w - 14.0 - sw, y + 15.0, &sp, 12.0, Face::Semibold, ctx.accent.lighten(0.2));
        c.icon(x + w - 14.0 - sw - 11.0, y + 23.0, ic::DOWNLOAD, 11.0, ctx.accent.lighten(0.2));
    }
    let empty = |c: &mut Canvas, title: &str, sub: &str| {
        c.icon(x + 30.0, y + 78.0, ic::DOWNLOAD, 20.0, DIM);
        c.text(x + 52.0, y + 62.0, title, 13.0, Face::Semibold, MUTED);
        c.text_fit(x + 52.0, y + 82.0, sub, 11.0, Face::Regular, DIM, w - 66.0);
    };
    match d.link {
        Link::Unknown => return,
        Link::NotRunning => {
            empty(c, if pt { "A Clepsidra não está aberta" } else { "Clepsidra isn't running" }, if pt { "Os downloads aparecem aqui enquanto ela estiver aberta" } else { "Downloads show up here while it's open" });
            o.hit(x, y + 44.0, w, h - 44.0, Action::OpenClepsidra);
            return;
        }
        Link::NeedsApproval => {
            empty(c, if pt { "Permita o HellDeck na Clepsidra" } else { "Allow HellDeck in Clepsidra" }, if pt { "Clique em Permitir na notificação da Clepsidra" } else { "Click Allow on Clepsidra's notification" });
            return;
        }
        Link::NeedsUpdate => {
            empty(c, if pt { "Atualize a Clepsidra" } else { "Update Clepsidra" }, if pt { "Esta versão ainda não mostra downloads aqui" } else { "This version can't share its downloads yet" });
            return;
        }
        Link::Ok => {}
    }
    if d.items.is_empty() {
        empty(c, if pt { "Nada baixando" } else { "Nothing downloading" }, if pt { "Tudo em dia" } else { "All caught up" });
        o.hit(x, y + 44.0, w, h - 44.0, Action::OpenClepsidra);
        return;
    }
    let row_h = 52.0;
    let mut ry = y + 46.0;
    let max = ((h - 50.0) / row_h).floor().max(1.0) as usize;
    let shown = d.items.len().min(max);
    for t in d.items.iter().take(shown) {
        let col = state_color(&t.state, ctx.accent);
        let a = Action::OpenClepsidra;
        if hovered(ctx, &a) {
            c.rrect(x + 6.0, ry - 4.0, w - 12.0, row_h - 2.0, 8.0, Color(255, 255, 255, 8));
        }
        let pct = t.label.clone().unwrap_or_else(|| match t.state.as_str() {
            "done" | "seed" => "Done".into(),
            _ => format!("{:.0}%", (t.progress * 100.0).clamp(0.0, 100.0)),
        });
        let pw = c.measure(&pct, 13.0, Face::Semibold);
        c.text(x + w - 14.0 - pw, ry, &pct, 13.0, Face::Semibold, col);
        if t.torbox {
            let tw = c.measure("TB", 9.5, Face::Semibold) + 10.0;
            let bx = x + w - 14.0 - pw - 8.0 - tw;
            c.card(bx, ry + 2.0, tw, 15.0, 4.0, Color::rgb(250, 204, 92).a(0.12), Color::rgb(250, 204, 92).a(0.35));
            c.text(bx + 5.0, ry + 3.0, "TB", 9.5, Face::Semibold, Color::rgb(250, 204, 92));
            c.text_fit(x + 14.0, ry, &t.name, 13.0, Face::Semibold, TEXT, w - 28.0 - pw - tw - 18.0);
        } else {
            c.text_fit(x + 14.0, ry, &t.name, 13.0, Face::Semibold, TEXT, w - 28.0 - pw - 10.0);
        }
        c.bar(x + 14.0, ry + 22.0, w - 28.0, 4.0, t.progress, col, TRACK);
        let meta = match t.state.as_str() {
            "dl" | "ext" => {
                let mut m = if t.size > 0 { format!("{} / {}", fmt_bytes(t.downloaded.min(t.size)), fmt_bytes(t.size)) } else { fmt_bytes(t.downloaded) };
                if t.down > 0 {
                    m.push_str(&format!("  ·  {}/s", fmt_bytes(t.down)));
                }
                if let Some(e) = t.eta {
                    m.push_str(&format!("  ·  {} {}", fmt_eta(e), if pt { "restantes" } else { "left" }));
                }
                if t.state == "ext" { t.status.clone() } else { m }
            }
            "done" | "seed" => format!("{}  ·  {}", fmt_bytes(t.size), t.status),
            _ => t.status.clone(),
        };
        c.text_fit(x + 14.0, ry + 31.0, &meta, 11.0, Face::Regular, MUTED, w - 28.0);
        o.hit(x + 6.0, ry - 4.0, w - 12.0, row_h - 2.0, a);
        ry += row_h;
    }
    if d.items.len() > shown {
        let more = format!("+{} {}", d.items.len() - shown, if pt { "na Clepsidra" } else { "more in Clepsidra" });
        c.text(x + 14.0, y + h - 18.0, &more, 11.0, Face::Regular, DIM);
    }
}

fn claude_card(c: &mut Canvas, ctx: &Ctx, y: f32) -> f32 {
    let (x, w) = (14.0, RIGHT_W - 28.0);
    let info = &ctx.live.claude;
    let h = 176.0;
    c.card(x, y, w, h, 12.0, CARD, BORDER);
    c.text(x + 14.0, y + 12.0, "Claude usage", 15.0, Face::Semibold, TEXT);
    let sub = info.limits.as_ref().map(|l| l.plan.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| "Claude Code · today".into());
    c.text_right(x + w - 14.0, y + 15.0, &sub, 11.0, Face::Regular, MUTED);

    let mut by = y + 44.0;
    if let Some(l) = &info.limits {
        for (label, pct, note) in [("Current session", l.session_pct, &l.session_note), ("Weekly limit", l.weekly_pct, &l.weekly_note)] {
            c.text(x + 14.0, by, label, 12.0, Face::Regular, Color::rgb(196, 203, 214));
            c.text_right(x + w - 14.0, by, note, 12.0, Face::Regular, MUTED);
            let p = pct.unwrap_or(0.0);
            c.bar(x + 14.0, by + 26.0, w - 28.0 - 54.0, 6.0, p / 100.0, CLAUDE, TRACK);
            c.text_right(x + w - 14.0, by + 17.0, &pct.map(|p| format!("{p:.0}%")).unwrap_or_else(|| "—".into()), 18.0, Face::Semibold, CLAUDE.lighten(0.15));
            by += 48.0;
        }
    } else {
        c.text(x + 14.0, by, &util::fmt_tokens(info.tokens_today), 34.0, Face::Semibold, CLAUDE.lighten(0.15));
        let tw = c.measure(&util::fmt_tokens(info.tokens_today), 34.0, Face::Semibold);
        c.text(x + 22.0 + tw, by + 18.0, "tokens today", 13.0, Face::Regular, MUTED);
        let hint = if info.logs_found { "Plan limits: set claude.limits_file (see README)" } else { "No Claude Code logs found yet" };
        c.text(x + 14.0, by + 52.0, hint, 11.0, Face::Regular, DIM);
        by += 96.0;
    }
    let mut px = x + 14.0;
    let pills = [format!("{} messages", info.messages_today), format!("{} sessions", info.sessions_today)];
    for p in pills {
        let w = c.measure(&p, 11.0, Face::Regular) + 16.0;
        c.rrect(px, by, w, 22.0, 6.0, Color(255, 255, 255, 13));
        c.text(px + 8.0, by + 3.0, &p, 11.0, Face::Regular, MUTED);
        px += w + 8.0;
    }
    y + h
}

fn wallpaper_card(c: &mut Canvas, o: &mut Out, ctx: &Ctx, y: f32) -> f32 {
    let (x, w) = (14.0, RIGHT_W - 28.0);
    let h = 330.0;
    c.card(x, y, w, h, 12.0, CARD, BORDER);
    c.text(x + 14.0, y + 12.0, "Wallpapers", 15.0, Face::Semibold, TEXT);
    let folder_name = PathBuf::from(util::expand(&ctx.cfg.wallpapers.folder))
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Choose folder".into());
    let label = folder_name;
    let fw = c.measure(&label, 11.0, Face::Regular).min(160.0) + 34.0;
    let fx = x + w - 14.0 - fw;
    let a = Action::WallFolder;
    c.card(fx, y + 9.0, fw, 26.0, 7.0, if hovered(ctx, &a) { CARD_HI } else { Color(255, 255, 255, 15) }, Color(255, 255, 255, 26));
    c.text_fit(fx + 10.0, y + 14.0, &label, 11.0, Face::Regular, Color::rgb(196, 203, 214), fw - 34.0);
    c.icon(fx + fw - 13.0, y + 22.0, '\u{E70D}', 8.0, MUTED);
    o.hit(fx, y + 9.0, fw, 26.0, a);

    let walls = &ctx.live.wallpapers;
    let pages = walls.len().div_ceil(9).max(1);
    let page = ctx.view.wall_page.min(pages - 1);
    let gy = y + 46.0;
    let gap = 8.0;
    let tw = (w - 28.0 - 2.0 * gap) / 3.0;
    let th = 64.0;
    if walls.is_empty() {
        c.text(x + 14.0, gy + 60.0, "No images here yet.", 13.0, Face::Semibold, MUTED);
        c.text(x + 14.0, gy + 82.0, "Click the folder button to pick your wallpaper folder.", 11.0, Face::Regular, DIM);
    }
    for i in 0..9 {
        let idx = page * 9 + i;
        let Some(p) = walls.get(idx) else { break };
        let (col, row) = ((i % 3) as f32, (i / 3) as f32);
        let (tx, ty) = (x + 14.0 + col * (tw + gap), gy + row * (th + gap));
        let key = p.to_string_lossy().to_string();
        if let Some(img) = ctx.live.images.get(&key) {
            c.image_cover(img, tx, ty, tw, th, 8.0);
        } else {
            c.rrect(tx, ty, tw, th, 8.0, CARD_HI);
        }
        let a = Action::Wall(idx);
        let selected = ctx.state.current_wallpaper.eq_ignore_ascii_case(&key);
        if selected {
            c.rrect_stroke(tx - 1.0, ty - 1.0, tw + 2.0, th + 2.0, 9.0, 2.0, ctx.accent);
        } else if hovered(ctx, &a) {
            c.rrect_stroke(tx, ty, tw, th, 8.0, 1.5, Color(255, 255, 255, 120));
        } else {
            c.rrect_stroke(tx, ty, tw, th, 8.0, 1.0, Color(255, 255, 255, 30));
        }
        o.hit(tx, ty, tw, th, a);
    }
    let fy = gy + 3.0 * th + 2.0 * gap + 14.0;
    icon_button(c, o, ctx, x + 14.0, fy, 34.0, 30.0, ic::LEFT, Action::WallPrev);
    c.text_center(x + 14.0 + 34.0 + 26.0, fy + 7.0, &format!("{} / {}", page + 1, pages), 12.0, Face::Regular, MUTED);
    icon_button(c, o, ctx, x + 14.0 + 86.0, fy, 34.0, 30.0, ic::RIGHT, Action::WallNext);
    let shuffle = match ctx.cfg.wallpapers.shuffle_minutes {
        0 => "Shuffle: off".to_string(),
        m if m % 60 == 0 => format!("Shuffle: {} h", m / 60),
        m => format!("Shuffle: {m} min"),
    };
    let fit = {
        let f = &ctx.cfg.wallpapers.fit;
        let mut ch = f.chars();
        ch.next().map(|c| c.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default()
    };
    let sw = c.measure(&shuffle, 11.0, Face::Regular) + 18.0;
    let sx = x + w - 14.0 - sw;
    let a = Action::WallShuffle;
    c.rrect(sx, fy + 2.0, sw, 26.0, 7.0, if hovered(ctx, &a) { CARD_HI } else { Color(255, 255, 255, 15) });
    c.text(sx + 9.0, fy + 7.0, &shuffle, 11.0, Face::Regular, Color::rgb(196, 203, 214));
    o.hit(sx, fy + 2.0, sw, 26.0, a);
    let fw2 = c.measure(&fit, 11.0, Face::Regular) + 18.0;
    c.rrect(sx - 6.0 - fw2, fy + 2.0, fw2, 26.0, 7.0, Color(255, 255, 255, 15));
    c.text(sx - 6.0 - fw2 + 9.0, fy + 7.0, &fit, 11.0, Face::Regular, Color::rgb(196, 203, 214));
    y + h
}

fn tasks_body(c: &mut Canvas, o: &mut Out, ctx: &Ctx, x: f32, y: f32, w: f32, h: f32) {
    let pt = ctx.cfg.language.starts_with("pt");
    let a = Action::AddTask;
    let bx = x + w - 14.0 - 28.0;
    c.circle(bx + 14.0, y + 22.0, 14.0, if hovered(ctx, &a) { Color::rgb(240, 100, 90) } else { Color::rgb(229, 83, 75) });
    c.icon(bx + 14.0, y + 22.0, ic::ADD, 12.0, Color::rgb(255, 255, 255));
    o.hit(bx, y + 8.0, 28.0, 28.0, a);
    let mut ty = y + 46.0;
    let row_h = 34.0;
    if ctx.state.tasks.is_empty() {
        let hint = if pt { "Digite + e a tarefa na pesquisa" } else { "Type + and a task in the search box" };
        c.text(x + 14.0, ty + 6.0, hint, 12.0, Face::Regular, DIM);
    }
    for (i, t) in ctx.state.tasks.iter().enumerate() {
        if ty + row_h > y + h - 6.0 {
            break;
        }
        let a = Action::Task(i);
        if hovered(ctx, &a) {
            c.rrect(x + 6.0, ty, w - 12.0, row_h - 2.0, 7.0, Color(255, 255, 255, 10));
        }
        let cy = ty + row_h / 2.0 - 1.0;
        if t.done {
            c.circle(x + 24.0, cy, 7.5, GREEN.a(0.9));
            c.icon(x + 24.0, cy, ic::CHECK, 9.0, Color::rgb(12, 30, 20));
        } else {
            c.circle_stroke(x + 24.0, cy, 7.0, 1.5, MUTED);
        }
        let tw = c.text_fit(x + 42.0, cy - 9.0, &t.text, 13.0, Face::Regular, if t.done { DIM } else { TEXT }, w - 60.0);
        if t.done {
            c.rrect(x + 42.0, cy, tw, 1.0, 0.0, DIM);
        }
        o.hit(x + 6.0, ty, w - 12.0, row_h - 2.0, a);
        ty += row_h;
    }
}
