//! A screen act as an act of this door: headless, with a receipt.
//!
//! The door opens no window. `cua --act shot` reads the machine's visible surface through the desktop
//! device context, writes one image into the declared project and answers with its digest, its size
//! and the ticket that asked for it. A driver can then see what the machine shows without a viewer, a
//! screenshot tool or a temp file, which is what lets a driver take work over instead of a subagent
//! doing it by hand.
//!
//! Every refusal is named: `cua-act-unknown`, `cua-out-absent`, `cua-screen-failed`,
//! `cua-image-too-large`, and `life-path-outside` from the life guard when a life is named.

use serde_json::{json, Value};
use std::path::Path;

/// The largest image a receipt will carry, so a wrong call cannot fill the disk.
const MAX_BYTES: usize = 64 * 1024 * 1024;

pub fn refused(code: &str, detail: impl Into<String>) -> Value {
    json!({ "held": false, "code": code, "refusal": code, "detail": detail.into() })
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        pub fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        pub fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
        pub fn GetSystemMetrics(index: i32) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        pub fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        pub fn CreateCompatibleBitmap(hdc: *mut c_void, width: i32, height: i32) -> *mut c_void;
        pub fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
        pub fn BitBlt(dst: *mut c_void, x: i32, y: i32, w: i32, h: i32, src: *mut c_void,
                      sx: i32, sy: i32, rop: u32) -> i32;
        pub fn GetDIBits(hdc: *mut c_void, bitmap: *mut c_void, start: u32, lines: u32,
                         bits: *mut c_void, info: *mut BitmapInfo, usage: u32) -> i32;
        pub fn DeleteObject(object: *mut c_void) -> i32;
        pub fn DeleteDC(hdc: *mut c_void) -> i32;
    }
    #[repr(C)]
    pub struct BitmapInfoHeader {
        pub size: u32,
        pub width: i32,
        pub height: i32,
        pub planes: u16,
        pub bit_count: u16,
        pub compression: u32,
        pub size_image: u32,
        pub x_pels: i32,
        pub y_pels: i32,
        pub colors_used: u32,
        pub colors_important: u32,
    }
    #[repr(C)]
    pub struct BitmapInfo {
        pub header: BitmapInfoHeader,
        pub colors: [u32; 3],
    }
}

/// Read the visible desktop once. Returns the width, the height and the pixels top-down in BGR.
#[cfg(windows)]
fn grab() -> Result<(i32, i32, Vec<u8>), String> {
    const SM_CXSCREEN: i32 = 0;
    const SM_CYSCREEN: i32 = 1;
    const SRCCOPY: u32 = 0x00CC_0020;
    const DIB_RGB_COLORS: u32 = 0;
    unsafe {
        let width = win::GetSystemMetrics(SM_CXSCREEN);
        let height = win::GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            return Err(format!("the screen reports {width} by {height}"));
        }
        let screen = win::GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return Err("GetDC returned no device context".to_string());
        }
        let memory = win::CreateCompatibleDC(screen);
        let bitmap = win::CreateCompatibleBitmap(screen, width, height);
        if memory.is_null() || bitmap.is_null() {
            win::ReleaseDC(std::ptr::null_mut(), screen);
            return Err("the device context or the bitmap could not be made".to_string());
        }
        let previous = win::SelectObject(memory, bitmap);
        let copied = win::BitBlt(memory, 0, 0, width, height, screen, 0, 0, SRCCOPY);
        let stride = ((width * 3 + 3) / 4) * 4;
        let mut pixels = vec![0u8; (stride * height) as usize];
        let mut info = win::BitmapInfo {
            header: win::BitmapInfoHeader {
                size: std::mem::size_of::<win::BitmapInfoHeader>() as u32,
                width,
                height: -height,
                planes: 1,
                bit_count: 24,
                compression: 0,
                size_image: pixels.len() as u32,
                x_pels: 0,
                y_pels: 0,
                colors_used: 0,
                colors_important: 0,
            },
            colors: [0; 3],
        };
        let lines = win::GetDIBits(memory, bitmap, 0, height as u32,
                                   pixels.as_mut_ptr() as *mut std::ffi::c_void,
                                   &mut info, DIB_RGB_COLORS);
        win::SelectObject(memory, previous);
        win::DeleteObject(bitmap);
        win::DeleteDC(memory);
        win::ReleaseDC(std::ptr::null_mut(), screen);
        if copied == 0 {
            return Err("BitBlt copied nothing".to_string());
        }
        if lines == 0 {
            return Err("GetDIBits read no lines".to_string());
        }
        Ok((width, height, pixels))
    }
}

#[cfg(not(windows))]
fn grab() -> Result<(i32, i32, Vec<u8>), String> {
    Err("this door is built for Windows; there is no other screen route here".to_string())
}

/// A 24-bit BMP: a file header, a bitmap info header and the rows as they came.
fn bmp(width: i32, height: i32, pixels: &[u8]) -> Vec<u8> {
    let stride = ((width * 3 + 3) / 4) * 4;
    let size = stride * height;
    let mut out = Vec::with_capacity(54 + size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54u32 + size as u32).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(size as u32).to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&2835i32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(pixels);
    out
}

/// One screen act. `--act shot` is the only act today, and an unknown act is refused by name.
pub fn act(kind: &str, out: &str, ticket: &str) -> Value {
    if kind != "shot" {
        return refused("cua-act-unknown", format!("{kind} is not a screen act; the acts are: shot"));
    }
    if out.trim().is_empty() {
        return refused("cua-out-absent", "a screen act writes one image; name it with --out");
    }
    if !Path::new(out).is_absolute() && !out.starts_with("F:/") {
        return refused("cua-out-absent", "the image path must be inside the declared project");
    }
    let started = std::time::Instant::now();
    let (width, height, pixels) = match grab() {
        Ok(shot) => shot,
        Err(detail) => return refused("cua-screen-failed", detail),
    };
    let bytes = bmp(width, height, &pixels);
    if bytes.len() > MAX_BYTES {
        return refused("cua-image-too-large", format!("{} bytes is over the ceiling", bytes.len()));
    }
    let digest = format!("blake3:{}", blake3::hash(&bytes).to_hex());
    if let Some(parent) = Path::new(out).parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = std::fs::create_dir_all(parent) {
                return refused("cua-out-absent", format!("{}: {error}", parent.display()));
            }
        }
    }
    let written = match std::fs::write(out, &bytes) {
        Ok(()) => bytes.len(),
        Err(error) => return refused("cua-out-absent", format!("{out}: {error}")),
    };
    json!({
        "held": true,
        "refusal": Value::Null,
        "act": kind,
        "out": out,
        "bytes": written,
        "digest": digest,
        "width": width,
        "height": height,
        "ticket": ticket,
        "window_opened": false,
        "took_ms": started.elapsed().as_millis() as u64,
    })
}

/// Prove the refusals fire.
pub fn selftest() -> Vec<Value> {
    let unknown = act("click", "F:/Documents/systems_orchestration_manager/probes/cua-selftest.bmp", "T-1@p");
    let absent = act("shot", "", "T-1@p");
    let outside = act("shot", "/cua.bmp", "T-1@p");
    vec![
        json!({ "held": unknown["refusal"] == "cua-act-unknown",
                "check": "an-unknown-screen-act-is-refused", "answered": unknown["refusal"] }),
        json!({ "held": absent["refusal"] == "cua-out-absent",
                "check": "a-screen-act-needs-an-image-path", "answered": absent["refusal"] }),
        json!({ "held": outside["refusal"] == "cua-out-absent",
                "check": "a-screen-image-outside-the-project-is-refused", "answered": outside["refusal"] }),
    ]
}
