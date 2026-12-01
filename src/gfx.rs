//! Software renderer: tiny-skia for shapes/images, fontdue for text (Windows' own Segoe fonts).
//! All public drawing calls take *logical* units; the canvas multiplies by the DPI scale.

use std::collections::HashMap;

use fontdue::{Font, FontSettings};
use tiny_skia::{
    FillRule, FilterQuality, Paint, Path, PathBuilder, Pattern, Pixmap, SpreadMode, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color(r, g, b, 255)
    }
    pub fn a(self, alpha: f32) -> Self {
        Color(self.0, self.1, self.2, (self.3 as f32 * alpha.clamp(0.0, 1.0)) as u8)
    }
    pub fn hex(s: &str, fallback: Color) -> Color {
        crate::util::parse_hex(s).map(|c| Color(c[0], c[1], c[2], c[3])).unwrap_or(fallback)
    }
    /// Mix toward white (t>0) — used for lighter label text of a tint.
    pub fn lighten(self, t: f32) -> Self {
        let m = |c: u8| (c as f32 + (255.0 - c as f32) * t) as u8;
        Color(m(self.0), m(self.1), m(self.2), self.3)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face {
    Regular,
    Semibold,
    Light,
    Icons,
}

pub struct Fonts {
    faces: Vec<(Face, Font)>,
    cache: HashMap<(Face, char, u32), (fontdue::Metrics, Vec<u8>)>,
}

fn load_font(files: &[&str]) -> Option<Font> {
    let dir = crate::util::env("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    for f in files {
        if let Ok(bytes) = std::fs::read(format!("{dir}\\Fonts\\{f}")) {
            if let Ok(font) = Font::from_bytes(bytes, FontSettings::default()) {
                return Some(font);
            }
        }
    }
    None
}

impl Fonts {
    pub fn load() -> Option<Fonts> {
        let regular = load_font(&["segoeui.ttf", "arial.ttf"])?;
        let mut faces = Vec::new();
        if let Some(f) = load_font(&["seguisb.ttf", "segoeuib.ttf"]) {
            faces.push((Face::Semibold, f));
        }
        if let Some(f) = load_font(&["segoeuisl.ttf", "segoeuil.ttf"]) {
            faces.push((Face::Light, f));
        }
        if let Some(f) = load_font(&["SegoeIcons.ttf", "segmdl2.ttf"]) {
            faces.push((Face::Icons, f));
        }
        faces.push((Face::Regular, regular));
        Some(Fonts { faces, cache: HashMap::new() })
    }

    fn font(&self, face: Face) -> &Font {
        self.faces
            .iter()
            .find(|(f, _)| *f == face)
            .or_else(|| self.faces.iter().find(|(f, _)| *f == Face::Regular))
            .map(|(_, f)| f)
            .expect("regular font")
    }

    fn glyph(&mut self, face: Face, ch: char, px: f32) -> &(fontdue::Metrics, Vec<u8>) {
        let key = (face, ch, (px * 4.0) as u32);
        if !self.cache.contains_key(&key) {
            let g = self.font(face).rasterize(ch, px);
            self.cache.insert(key, g);
        }
        &self.cache[&key]
    }

    fn advance(&mut self, face: Face, ch: char, px: f32) -> f32 {
        self.font(face).metrics(ch, px).advance_width
    }

    fn ascent(&self, face: Face, px: f32) -> f32 {
        self.font(face).horizontal_line_metrics(px).map(|m| m.ascent).unwrap_or(px * 0.8)
    }
}

/// A decoded image, premultiplied RGBA.
pub struct Img {
    pub pix: Pixmap,
}

impl Img {
    /// Build from BGRA rows (Windows bitmaps). `premultiplied` says whether colour is already
    /// multiplied by alpha; `opaque` forces alpha to 255 (thumbnails often carry alpha = 0).
    pub fn from_bgra(w: u32, h: u32, data: &[u8], premultiplied: bool, opaque: bool) -> Option<Img> {
        let mut pix = Pixmap::new(w, h)?;
        let out = pix.data_mut();
        for (i, px) in data.chunks_exact(4).enumerate().take((w * h) as usize) {
            let (b, g, r) = (px[0] as u32, px[1] as u32, px[2] as u32);
            let a = if opaque { 255 } else { px[3] as u32 };
            let (r, g, b) = if premultiplied || a == 255 {
                (r.min(a), g.min(a), b.min(a))
            } else {
                (r * a / 255, g * a / 255, b * a / 255)
            };
            out[i * 4] = r as u8;
            out[i * 4 + 1] = g as u8;
            out[i * 4 + 2] = b as u8;
            out[i * 4 + 3] = a as u8;
        }
        Some(Img { pix })
    }
    pub fn w(&self) -> f32 {
        self.pix.width() as f32
    }
    pub fn h(&self) -> f32 {
        self.pix.height() as f32
    }
}

pub struct Canvas<'a> {
    pub pix: Pixmap,
    pub s: f32,
    pub fonts: &'a mut Fonts,
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.0, c.1, c.2, c.3);
    p.anti_alias = true;
    p
}

pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

impl<'a> Canvas<'a> {
    pub fn new(w: f32, h: f32, s: f32, fonts: &'a mut Fonts) -> Option<Canvas<'a>> {
        let pix = Pixmap::new((w * s).ceil().max(1.0) as u32, (h * s).ceil().max(1.0) as u32)?;
        Some(Canvas { pix, s, fonts })
    }

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color) {
        let s = self.s;
        if let Some(p) = rrect_path(x * s, y * s, w * s, h * s, r * s) {
            self.pix.fill_path(&p, &paint(fill), FillRule::Winding, Transform::identity(), None);
        }
    }

    pub fn rrect_stroke(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, c: Color) {
        let s = self.s;
        let i = width / 2.0;
        if let Some(p) = rrect_path((x + i) * s, (y + i) * s, (w - width) * s, (h - width) * s, r * s) {
            let st = Stroke { width: width * s, ..Stroke::default() };
            self.pix.stroke_path(&p, &paint(c), &st, Transform::identity(), None);
        }
    }

    /// Rounded card with a hairline border.
    pub fn card(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Color, border: Color) {
        self.rrect(x, y, w, h, r, fill);
        self.rrect_stroke(x, y, w, h, r, 1.0, border);
    }

    pub fn circle_stroke(&mut self, cx: f32, cy: f32, r: f32, width: f32, c: Color) {
        let s = self.s;
        if let Some(p) = PathBuilder::from_circle(cx * s, cy * s, r * s) {
            let st = Stroke { width: width * s, ..Stroke::default() };
            self.pix.stroke_path(&p, &paint(c), &st, Transform::identity(), None);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Color) {
        let s = self.s;
        if let Some(p) = PathBuilder::from_circle(cx * s, cy * s, r * s) {
            self.pix.fill_path(&p, &paint(c), FillRule::Winding, Transform::identity(), None);
        }
    }

    /// Horizontal progress bar.
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, frac: f32, fg: Color, bg: Color) {
        self.rrect(x, y, w, h, h / 2.0, bg);
        let f = frac.clamp(0.0, 1.0);
        if f > 0.0 {
            self.rrect(x, y, (w * f).max(h), h, h / 2.0, fg);
        }
    }

    /// Draw `img` into a rounded box, cropped to cover it.
    pub fn image_cover(&mut self, img: &Img, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let s = self.s;
        let (bx, by, bw, bh) = (x * s, y * s, w * s, h * s);
        let k = (bw / img.w()).max(bh / img.h());
        let tx = bx + (bw - img.w() * k) / 2.0;
        let ty = by + (bh - img.h() * k) / 2.0;
        self.fill_with_image(img, bx, by, bw, bh, r * s, Transform::from_row(k, 0.0, 0.0, k, tx, ty));
    }

    /// Draw `img` fitted inside a box, keeping its aspect ratio (icons).
    pub fn image_fit(&mut self, img: &Img, x: f32, y: f32, w: f32, h: f32) {
        let s = self.s;
        let (bw, bh) = (w * s, h * s);
        let k = (bw / img.w()).min(bh / img.h());
        let (dw, dh) = (img.w() * k, img.h() * k);
        let (dx, dy) = (x * s + (bw - dw) / 2.0, y * s + (bh - dh) / 2.0);
        self.fill_with_image(img, dx, dy, dw, dh, 0.0, Transform::from_row(k, 0.0, 0.0, k, dx, dy));
    }

    fn fill_with_image(&mut self, img: &Img, x: f32, y: f32, w: f32, h: f32, r: f32, t: Transform) {
        let Some(path) = rrect_path(x, y, w, h, r) else { return };
        let mut p = Paint::default();
        p.anti_alias = true;
        p.shader = Pattern::new(img.pix.as_ref(), SpreadMode::Pad, FilterQuality::Bicubic, 1.0, t);
        self.pix.fill_path(&path, &p, FillRule::Winding, Transform::identity(), None);
    }

    pub fn measure(&mut self, text: &str, size: f32, face: Face) -> f32 {
        let px = size * self.s;
        text.chars().map(|c| self.fonts.advance(face, c, px)).sum::<f32>() / self.s
    }

    /// Draw text with its top-left at (x, y) (logical). Returns the logical width drawn.
    pub fn text(&mut self, x: f32, y: f32, text: &str, size: f32, face: Face, c: Color) -> f32 {
        let s = self.s;
        let px = size * s;
        let baseline = y * s + self.fonts.ascent(face, px);
        let mut pen = x * s;
        let (pw, ph) = (self.pix.width() as i32, self.pix.height() as i32);
        for ch in text.chars() {
            let (m, cov) = {
                let g = self.fonts.glyph(face, ch, px);
                (g.0, &g.1)
            };
            let gx = (pen + m.xmin as f32).round() as i32;
            let gy = (baseline - m.height as f32 - m.ymin as f32).round() as i32;
            let data = self.pix.data_mut();
            for row in 0..m.height as i32 {
                let py = gy + row;
                if py < 0 || py >= ph {
                    continue;
                }
                for col in 0..m.width as i32 {
                    let pxx = gx + col;
                    if pxx < 0 || pxx >= pw {
                        continue;
                    }
                    let a = cov[(row * m.width as i32 + col) as usize] as u32;
                    if a == 0 {
                        continue;
                    }
                    let sa = c.3 as u32 * a / 255;
                    let i = ((py * pw + pxx) * 4) as usize;
                    let inv = 255 - sa;
                    data[i] = (c.0 as u32 * sa / 255 + data[i] as u32 * inv / 255) as u8;
                    data[i + 1] = (c.1 as u32 * sa / 255 + data[i + 1] as u32 * inv / 255) as u8;
                    data[i + 2] = (c.2 as u32 * sa / 255 + data[i + 2] as u32 * inv / 255) as u8;
                    data[i + 3] = (sa + data[i + 3] as u32 * inv / 255) as u8;
                }
            }
            pen += m.advance_width;
        }
        (pen - x * s) / s
    }

    /// Text clipped to `max_w` with an ellipsis.
    pub fn text_fit(&mut self, x: f32, y: f32, text: &str, size: f32, face: Face, c: Color, max_w: f32) -> f32 {
        if self.measure(text, size, face) <= max_w {
            return self.text(x, y, text, size, face, c);
        }
        let mut t: String = text.to_string();
        while !t.is_empty() && self.measure(&format!("{t}…"), size, face) > max_w {
            t.pop();
        }
        self.text(x, y, &format!("{}…", t.trim_end()), size, face, c)
    }

    pub fn text_center(&mut self, cx: f32, y: f32, text: &str, size: f32, face: Face, c: Color) {
        let w = self.measure(text, size, face);
        self.text(cx - w / 2.0, y, text, size, face, c);
    }

    pub fn text_right(&mut self, rx: f32, y: f32, text: &str, size: f32, face: Face, c: Color) {
        let w = self.measure(text, size, face);
        self.text(rx - w, y, text, size, face, c);
    }

    /// A Segoe Fluent Icons glyph centred on (cx, cy).
    pub fn icon(&mut self, cx: f32, cy: f32, glyph: char, size: f32, c: Color) {
        let w = self.measure(&glyph.to_string(), size, Face::Icons);
        // Fluent icon glyphs sit on a square em box; ascent-based placement centres them well.
        self.text(cx - w / 2.0, cy - size * 0.52, &glyph.to_string(), size, Face::Icons, c);
    }
}

/// Segoe Fluent Icons / MDL2 code points used across the UI.
pub mod ic {
    pub const PLAY: char = '\u{E768}';
    pub const PAUSE: char = '\u{E769}';
    pub const PREV: char = '\u{E892}';
    pub const NEXT: char = '\u{E893}';
    pub const GAMEPAD: char = '\u{E7FC}';
    pub const HEADSET: char = '\u{E95B}';
    pub const KEYBOARD: char = '\u{E92E}';
    pub const MOUSE: char = '\u{E962}';
    pub const PHONE: char = '\u{E8EA}';
    pub const SEARCH: char = '\u{E721}';
    pub const SETTINGS: char = '\u{E713}';
    pub const ADD: char = '\u{E710}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const LEFT: char = '\u{E76B}';
    pub const RIGHT: char = '\u{E76C}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const CHECK: char = '\u{E73E}';
    pub const APP: char = '\u{ECAA}';
    pub const PLUG: char = '\u{E83E}';
}
