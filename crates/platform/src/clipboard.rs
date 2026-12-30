// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Borrows the clipboard to paste a response, then puts the old content back.
//!
//! Formats: <https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats>

use std::{io, ptr, slice, thread, time::Duration};
use windows_sys::Win32::Foundation::{GlobalFree, HWND};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Ole::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE};

/// Time the target gets to read the clipboard before it is restored.
/// shortcut: fixed wait; switch to delayed rendering if a slow app pastes the old text.
const READ_TIME: Duration = Duration::from_millis(400);
/// Another program may hold the clipboard for a moment.
const OPEN_ATTEMPTS: u32 = 20;

/// Every memory-backed format with its bytes.
type Content = Vec<(u32, Vec<u8>)>;

/// Puts `text` on the clipboard, runs `press` (the paste keys) and restores what
/// was there before, unless the user copied something in the meantime.
pub fn paste(text: &str, press: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    let previous = read()?;
    let bytes = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    write(&vec![(u32::from(CF_UNICODETEXT), bytes)])?;
    let ours = sequence();
    let pressed = press();
    thread::sleep(READ_TIME);
    if sequence() == ours {
        write(&previous)?;
    }
    pressed
}

fn sequence() -> u32 {
    // SAFETY: no preconditions.
    unsafe { GetClipboardSequenceNumber() }
}

/// An open clipboard. `SetClipboardData` needs an owner window, so it makes one.
struct Open(HWND);

impl Open {
    fn new() -> io::Result<Self> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a message-only window of a built-in class with a NUL-terminated name.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        for _ in 0..OPEN_ATTEMPTS {
            // SAFETY: `window` is a window of this thread.
            if unsafe { OpenClipboard(window) } != 0 {
                return Ok(Self(window));
            }
            thread::sleep(Duration::from_millis(10));
        }
        let error = io::Error::last_os_error();
        // SAFETY: the window was created above.
        unsafe { DestroyWindow(window) };
        Err(error)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the clipboard is open and the window is ours.
        unsafe {
            CloseClipboard();
            DestroyWindow(self.0);
        }
    }
}

/// These formats hold GDI handles, not memory. Windows rebuilds bitmaps from
/// the `CF_DIB` copy that comes with them.
fn is_memory(format: u32) -> bool {
    let Ok(format) = u16::try_from(format) else {
        return true;
    };
    !matches!(
        format,
        CF_BITMAP
            | CF_PALETTE
            | CF_METAFILEPICT
            | CF_ENHMETAFILE
            | CF_OWNERDISPLAY
            | CF_DSPBITMAP
            | CF_DSPMETAFILEPICT
            | CF_DSPENHMETAFILE
            | CF_GDIOBJFIRST..=CF_GDIOBJLAST
    )
}

fn read() -> io::Result<Content> {
    let _open = Open::new()?;
    let mut content = Content::new();
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open. Handles stay owned by the clipboard and
        // are only copied from while locked.
        unsafe {
            format = EnumClipboardFormats(format);
            if format == 0 {
                return Ok(content);
            }
            if !is_memory(format) {
                continue;
            }
            let handle = GetClipboardData(format);
            if handle.is_null() {
                continue;
            }
            let data = GlobalLock(handle);
            if data.is_null() {
                continue;
            }
            let bytes = slice::from_raw_parts(data.cast::<u8>(), GlobalSize(handle)).to_vec();
            GlobalUnlock(handle);
            content.push((format, bytes));
        }
    }
}

fn write(content: &Content) -> io::Result<()> {
    let _open = Open::new()?;
    // SAFETY: the clipboard is open and owned by our window.
    if unsafe { EmptyClipboard() } == 0 {
        return Err(io::Error::last_os_error());
    }
    for (format, bytes) in content {
        put(*format, bytes)?;
    }
    // Keeps trigger responses out of clipboard history and cloud sync.
    let name: Vec<u16> = "ExcludeClipboardContentFromMonitorProcessing\0"
        .encode_utf16()
        .collect();
    // SAFETY: the name is NUL-terminated.
    let exclude = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
    if exclude != 0 {
        put(exclude, &[0; 4])?;
    }
    Ok(())
}

/// Call only while the clipboard is open.
fn put(format: u32, bytes: &[u8]) -> io::Result<()> {
    // SAFETY: the allocation is at least as large as the copy. After a successful
    // SetClipboardData the system owns it; on failure it is freed here.
    unsafe {
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let data = GlobalLock(handle);
        if data.is_null() {
            let error = io::Error::last_os_error();
            GlobalFree(handle);
            return Err(error);
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast::<u8>(), bytes.len());
        GlobalUnlock(handle);
        if SetClipboardData(format, handle).is_null() {
            let error = io::Error::last_os_error();
            GlobalFree(handle);
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_restores_previous_content() {
        let custom = 0xC0F0;
        write(&vec![
            (u32::from(CF_UNICODETEXT), vec![b'a', 0, 0, 0]),
            (custom, vec![1, 2, 3, 4]),
        ])
        .unwrap();
        let before = read().unwrap();
        let mut pasted = Content::new();
        paste("Здравствуйте", || {
            pasted = read()?;
            Ok(())
        })
        .unwrap();
        let text = |c: &Content| c.iter().find(|(f, _)| *f == u32::from(CF_UNICODETEXT)).cloned();
        let expected: Vec<u8> = "Здравствуйте\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(text(&pasted).unwrap().1.starts_with(&expected));
        assert_eq!(text(&read().unwrap()), text(&before));
    }
}
