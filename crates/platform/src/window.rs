// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Information about the focused window.

use crate::OWN_INPUT;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
};

/// Turns off the grow-in animation Windows plays when a window is shown, so a
/// full-screen dim only fades.
pub fn no_transitions(window: isize) {
    let on: i32 = 1;
    // SAFETY: the value is a BOOL that outlives the call, and its size is passed.
    unsafe {
        DwmSetWindowAttribute(
            window as _,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            (&raw const on).cast(),
            size_of::<i32>() as u32,
        );
    }
}

/// Executable name of the focused window, lowercased, e.g. `chrome.exe`.
pub fn foreground_process() -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: `length` holds the buffer size; the handle is closed exactly once.
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
    }
    let path = String::from_utf16_lossy(&buffer[..length as usize]);
    path.rsplit('\\').next().map(str::to_lowercase)
}

/// The focused window, to return to it later.
pub fn foreground() -> isize {
    // SAFETY: takes no arguments and returns a handle or null.
    unsafe { GetForegroundWindow() as isize }
}

/// Focuses a window remembered with [`foreground`]. Windows allows this while
/// our own window has the focus; a closed window is ignored.
pub fn focus(handle: isize) {
    if handle != 0 {
        // SAFETY: an invalid handle only makes the call fail.
        unsafe { SetForegroundWindow(handle as _) };
    }
}

/// Brings our own window to the front. Windows only allows that to whoever made
/// the last input, so a key that means nothing is sent first. Without this the
/// window library taps Alt instead, which lets go of a held Alt+Z.
pub fn take(handle: isize) {
    const UNASSIGNED_KEY: u16 = 0xE8;
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: UNASSIGNED_KEY,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT,
            },
        },
    };
    let inputs = [key(0), key(KEYEVENTF_KEYUP)];
    // SAFETY: the array and the size describe two initialized INPUT values; an
    // invalid window handle only makes the last call fail.
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32);
        SetForegroundWindow(handle as _);
    }
}
