//! Bare application marks in one RGBA-free format: a 64 by 64 alpha mask.
//! See scripts/render-setup-marks.py to regenerate them from Design SVG assets.

use windows_sys::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HDC, SRCCOPY, StretchDIBits,
    },
};

const SIDE: i32 = 64;
const PIXELS: usize = SIDE as usize * SIDE as usize;

fn mask(id: &str) -> &'static [u8; PIXELS] {
    match id {
        "native.path" => include_bytes!("../assets/marks/path.mask"),
        "native.flow" => include_bytes!("../assets/marks/flow.mask"),
        "native.pack" => include_bytes!("../assets/marks/pack.mask"),
        "native.srez" => include_bytes!("../assets/marks/srez.mask"),
        "native.clip" => include_bytes!("../assets/marks/clip.mask"),
        "native.hub" => include_bytes!("../assets/marks/hub.mask"),
        "native.run" => include_bytes!("../assets/marks/run.mask"),
        "native.shift" => include_bytes!("../assets/marks/shift.mask"),
        "native.ctrl" => include_bytes!("../assets/marks/ctrl.mask"),
        _ => include_bytes!("../assets/marks/native.mask"),
    }
}

pub fn draw(dc: HDC, id: &str, x: i32, y: i32, dim: i32, ink: COLORREF, paper: COLORREF) {
    // Composited with the actual client color, never a logo tile. Windows DIBs store BGRX.
    let color = |index: u32, alpha: u32| -> u32 {
        let front = (ink >> index) & 255u32;
        let back = (paper >> index) & 255u32;
        (front * alpha + back * (255u32 - alpha) + 127u32) / 255u32
    };
    let mut image = [0u32; PIXELS];
    for (out, a) in image.iter_mut().zip(mask(id)) {
        let a = u32::from(*a);
        *out = color(0, a) << 16 | color(8, a) << 8 | color(16, a);
    }
    let bitmap = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIDE,
            biHeight: -SIDE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        StretchDIBits(
            dc,
            x,
            y,
            dim,
            dim,
            0,
            0,
            SIDE,
            SIDE,
            image.as_ptr().cast(),
            &bitmap,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}
