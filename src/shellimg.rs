//! Images from Windows itself: shell icons/thumbnails (any file, shortcut or UWP app) and
//! WIC decoding of in-memory images (album art). No image codecs are bundled.

use windows::core::GUID;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
    SIIGBF_THUMBNAILONLY,
};

use crate::gfx::Img;
use crate::util::Wide;

fn hbitmap_to_img(hbm: HBITMAP, opaque: bool) -> Option<Img> {
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(hbm.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(dc, hbm, 0, h as u32, Some(buf.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if lines == 0 {
            return None;
        }
        // Photos frequently come back with alpha = 0 everywhere; treat those as opaque.
        let all_clear = buf.chunks_exact(4).all(|p| p[3] == 0);
        Img::from_bgra(w as u32, h as u32, &buf, true, opaque || all_clear)
    }
}

fn shell_image(path: &str, px: i32, flags: SIIGBF, opaque: bool) -> Option<Img> {
    unsafe {
        let wide = Wide::new(path);
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(wide.pcwstr(), None).ok()?;
        let hbm = factory.GetImage(SIZE { cx: px, cy: px }, flags).ok()?;
        let img = hbitmap_to_img(hbm, opaque);
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        img
    }
}

/// High-resolution icon for an exe / lnk / png / ico / `shell:AppsFolder\…` entry.
pub fn icon(path: &str, px: i32) -> Option<Img> {
    // Image files: use their thumbnail (keeps custom PNG icons crisp and transparent).
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".webp") {
        return shell_image(path, px, SIIGBF_BIGGERSIZEOK, false)
            .or_else(|| shell_image(path, px, SIIGBF_ICONONLY, false));
    }
    shell_image(path, px, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK, false)
}

/// Photo thumbnail from the Windows thumbnail cache (fast, no decoding here).
pub fn thumbnail(path: &str, px: i32) -> Option<Img> {
    shell_image(path, px, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK, true)
        .or_else(|| shell_image(path, px, SIIGBF_BIGGERSIZEOK, true))
}

/// Decode an encoded image (JPEG/PNG/…) held in memory, scaled to fit `max` px.
pub fn decode(bytes: &[u8], max: u32) -> Option<Img> {
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, &GUID::zeroed() as *const GUID, WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        let (mut w, mut h) = (0u32, 0u32);
        frame.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let k = (max as f32 / w.max(h) as f32).min(1.0);
        let (tw, th) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler.Initialize(&frame, tw, th, WICBitmapInterpolationModeFant).ok()?;
        let conv = factory.CreateFormatConverter().ok()?;
        conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)
            .ok()?;
        let mut buf = vec![0u8; (tw * th * 4) as usize];
        conv.CopyPixels(std::ptr::null(), tw * 4, &mut buf).ok()?;
        Img::from_bgra(tw, th, &buf, true, false)
    }
}
