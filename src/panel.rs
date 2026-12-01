//! One floating panel = one layered, topmost, tool window with DWM acrylic behind it.
//! Content is drawn into a premultiplied pixmap and pushed with UpdateLayeredWindow.

use std::ffi::c_void;

use tiny_skia::Pixmap;
use windows::core::{s, w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateRoundRectRgn, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, SetWindowRgn, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::ui::Hit;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Center,
    Right,
    Hellight,
}

pub struct Panel {
    pub side: Side,
    pub hwnd: HWND,
    /// Physical position and size.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub hits: Vec<Hit>,
    pub hover: Option<usize>,
    pub alpha: u8,
}

pub const PANEL_CLASS: PCWSTR = w!("HellDeckPanel");

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    gradient: u32,
    anim: u32,
}

#[repr(C)]
struct CompositionData {
    attrib: u32,
    data: *mut c_void,
    size: usize,
}

type SetWca = unsafe extern "system" fn(HWND, *mut CompositionData) -> i32;

/// Undocumented-but-stable user32 call used by every acrylic shell mod.
fn set_acrylic(hwnd: HWND, enable: bool, tint_rgb: (u8, u8, u8)) {
    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(f) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else { return };
        let f: SetWca = std::mem::transmute(f);
        let (r, g, b) = tint_rgb;
        let mut policy = AccentPolicy {
            state: if enable { 4 } else { 0 }, // ACCENT_ENABLE_ACRYLICBLURBEHIND
            flags: 2,
            // ABGR; alpha must stay > 0 or DWM paints black.
            gradient: (0x10u32 << 24) | ((b as u32) << 16) | ((g as u32) << 8) | r as u32,
            anim: 0,
        };
        let mut data = CompositionData {
            attrib: 19, // WCA_ACCENT_POLICY
            data: &mut policy as *mut _ as *mut c_void,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        f(hwnd, &mut data);
    }
}

impl Panel {
    pub fn create(side: Side, owner_instance: windows::Win32::Foundation::HINSTANCE) -> windows::core::Result<Panel> {
        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        if side != Side::Center && side != Side::Hellight {
            // Side panels never take focus, so clicking them doesn't dismiss the hub.
            ex |= WS_EX_NOACTIVATE;
        }
        if side == Side::Left {
            ex |= WS_EX_ACCEPTFILES;
        }
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                PANEL_CLASS,
                w!("HellDeck"),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                owner_instance,
                None,
            )?
        };
        unsafe {
            let pref: u32 = 2; // DWMWCP_ROUND
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const c_void,
                4,
            );
        }
        Ok(Panel { side, hwnd, x: 0, y: 0, w: 10, h: 10, hits: Vec::new(), hover: None, alpha: 0 })
    }

    pub fn place(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, acrylic: bool, tint: (u8, u8, u8)) {
        self.x = x;
        self.y = y;
        self.w = w;
        self.h = h;
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE,
            );
            // Clip the blur to the rounded shape.
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius * 2, radius * 2);
            SetWindowRgn(self.hwnd, rgn, false);
        }
        set_acrylic(self.hwnd, acrylic, tint);
    }

    /// Push a freshly rendered RGBA (premultiplied) pixmap to the window.
    pub fn present(&self, pix: &Pixmap) {
        let (w, h) = (pix.width() as i32, pix.height() as i32);
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(screen);
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(dib) = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                return;
            };
            if !bits.is_null() {
                let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
                for (d, s) in dst.chunks_exact_mut(4).zip(pix.data().chunks_exact(4)) {
                    d[0] = s[2];
                    d[1] = s[1];
                    d[2] = s[0];
                    d[3] = s[3];
                }
            }
            let old = SelectObject(mem, HGDIOBJ(dib.0));
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: self.alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let pt_dst = POINT { x: self.x, y: self.y };
            let size = SIZE { cx: w, cy: h };
            let pt_src = POINT { x: 0, y: 0 };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                screen,
                Some(&pt_dst),
                Some(&size),
                mem,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(mem, old);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
        }
    }

    /// Move the window and change its overall opacity without repainting (animation frames).
    /// `self.x/self.y` stay the resting position.
    pub fn frame(&mut self, x: i32, y: i32, a: u8) {
        self.alpha = a;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: a,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let pt = POINT { x, y };
        unsafe {
            let _ = UpdateLayeredWindow(self.hwnd, None, Some(&pt), None, None, None, COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    pub fn show(&self, activate: bool) {
        unsafe {
            let _ = ShowWindow(self.hwnd, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
            let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}
