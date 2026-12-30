// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Administrator rights. A program started as administrator ignores input from a
//! program without them.

use std::fs::File;
use std::os::windows::{ffi::OsStrExt, io::IntoRawHandle};
use std::{env, io, mem, process, ptr};
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AllocConsole, AttachConsole, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
    STD_OUTPUT_HANDLE, SetStdHandle,
};
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNORMAL};

/// Names the copy that the new one replaces.
const AFTER: &str = "--after";
const LONGEST_WAIT_MS: u32 = 10_000;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Waits until the copy that started this one is gone; otherwise this one would
/// take itself for a second start and quit.
pub fn wait_for_previous() {
    let pid = env::args().skip_while(|a| a != AFTER).nth(1);
    let Some(pid) = pid.and_then(|pid| pid.parse().ok()) else {
        return;
    };
    // SAFETY: the handle is checked and closed once. A process already gone gives none.
    unsafe {
        let previous = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !previous.is_null() {
            WaitForSingleObject(previous, LONGEST_WAIT_MS);
            CloseHandle(previous);
        }
    }
}

/// Takes the console the app was started from, or opens one. A program with windows
/// has none by itself.
pub fn use_console() {
    // SAFETY: no pointers are involved.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            AllocConsole();
        }
    }
    // Such a program may have started without input and output, so they are set anew.
    let handles = [
        (STD_INPUT_HANDLE, "CONIN$"),
        (STD_OUTPUT_HANDLE, "CONOUT$"),
        (STD_ERROR_HANDLE, "CONOUT$"),
    ];
    for (which, name) in handles {
        if let Ok(console) = File::options().read(true).write(true).open(name) {
            // SAFETY: the handle is open and given away, so nothing closes it.
            unsafe { SetStdHandle(which, console.into_raw_handle()) };
        }
    }
}

/// The app has no console, so a failed start would otherwise look like nothing.
pub fn alert(text: &str) {
    let (text, title) = (wide(text), wide("Tools Support"));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

/// Libraries are then taken only from Windows and the app's own folder, never
/// from the current folder or `PATH`.
pub fn restrict_dll_search() {
    // SAFETY: takes a flag only. A failure leaves the default search order.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) };
}

pub fn is_elevated() -> bool {
    // SAFETY: the token handle is closed once; the buffer matches the size passed.
    unsafe {
        let mut token = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = mem::zeroed();
        let mut size = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&raw mut elevation).cast(),
            mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Starts a second copy of the app with administrator rights (Windows asks the
/// user first). The caller then exits.
pub fn restart_elevated() -> io::Result<()> {
    let exe: Vec<u16> = env::current_exe()?.as_os_str().encode_wide().chain([0]).collect();
    let verb = wide("runas");
    let arguments = wide(&format!("{AFTER} {}", process::id()));
    // SAFETY: all strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            exe.as_ptr(),
            arguments.as_ptr(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Values of 32 and below are error codes, e.g. the user pressed "No".
    if result as usize <= 32 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
