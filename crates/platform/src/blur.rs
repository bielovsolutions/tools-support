// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Blur of what lies behind a small window, for a see-through plate drawn on it.
//!
//! The documented system backdrop turns into a flat colour on a window without
//! focus, and overlays never have it. The accent policy used here keeps working
//! there, but it is not documented: should a Windows update drop it, the overlay
//! looks as it did without blur.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;

#[repr(C)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    /// `0xAABBGGRR`; a zero alpha would turn the effect off.
    gradient: u32,
    animation: u32,
}

#[repr(C)]
struct CompositionData {
    attribute: u32,
    data: *mut c_void,
    size: usize,
}

type SetComposition = unsafe extern "system" fn(HWND, *mut CompositionData) -> i32;

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;
const ACCENT_ACRYLIC: u32 = 4;
const CORNERS_DEFAULT: u32 = 0;
const CORNERS_ROUND: u32 = 2;
const NO_BORDER: u32 = 0xFFFF_FFFE;
const DEFAULT_BORDER: u32 = 0xFFFF_FFFF;

fn set_attribute(window: HWND, attribute: i32, value: u32) -> bool {
    // SAFETY: the value is four bytes that outlive the call, and its size is passed.
    let result = unsafe {
        DwmSetWindowAttribute(
            window,
            attribute as u32,
            (&raw const value).cast(),
            size_of::<u32>() as u32,
        )
    };
    result >= 0
}

/// Switches the blur behind a window on or off. `radius` is the corner radius of
/// the plate in physical pixels.
pub fn set(window: isize, on: bool, radius: i32) {
    let window = window as HWND;
    let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    // SAFETY: both names are zero-terminated; user32 is loaded in every window process.
    let found = unsafe {
        GetProcAddress(
            GetModuleHandleW(user32.as_ptr()),
            c"SetWindowCompositionAttribute".as_ptr().cast(),
        )
    };
    let Some(found) = found else { return };
    // SAFETY: this is the signature of the function of that name.
    let set_composition: SetComposition = unsafe { std::mem::transmute(found) };
    let mut policy = AccentPolicy {
        state: if on { ACCENT_ACRYLIC } else { ACCENT_DISABLED },
        flags: 0,
        gradient: 0x0110_1010,
        animation: 0,
    };
    let mut data = CompositionData {
        attribute: WCA_ACCENT_POLICY,
        data: (&raw mut policy).cast(),
        size: size_of::<AccentPolicy>(),
    };
    // SAFETY: `data` points at `policy`, both alive for the call.
    unsafe { set_composition(window, &mut data) };

    set_attribute(
        window,
        DWMWA_BORDER_COLOR,
        if on { NO_BORDER } else { DEFAULT_BORDER },
    );
    let corners = if on { CORNERS_ROUND } else { CORNERS_DEFAULT };
    if set_attribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, corners) {
        return;
    }
    // Windows 10 has no rounded corners of its own: the window is cut instead.
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `rect` is writable; the region belongs to the system once set.
    unsafe {
        let region = if on && GetWindowRect(window, &mut rect) != 0 {
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2)
        } else {
            std::ptr::null_mut()
        };
        SetWindowRgn(window, region, 1);
    }
}
