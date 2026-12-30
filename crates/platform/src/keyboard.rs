// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Low-level keyboard and mouse hook. Works in every application.

// Clippy reports this on windows-gnu even for `const` initialisers.
#![allow(clippy::missing_const_for_thread_local)]

use crate::OWN_INPUT;
use std::cell::RefCell;
use std::{io, ptr};
use ts_core::input::{InputEvent, is_repeat};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Ask `ToUnicodeEx` not to disturb dead keys (Windows 10 1607 and newer).
const KEEP_KEYBOARD_STATE: u32 = 1 << 2;

#[derive(Debug, Clone, Copy)]
pub struct KeyPress {
    pub vk: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The key is being held down and Windows repeats it.
    pub repeat: bool,
    /// What the press means for text being typed; `None` for keys that don't touch it.
    pub input: Option<InputEvent>,
}

/// Returns `true` to block the key so the focused application never sees it.
type Handler = Box<dyn FnMut(KeyPress) -> bool>;

#[derive(Default)]
struct HookState {
    handler: Option<Handler>,
    foreground: usize,
}

thread_local! {
    static STATE: RefCell<HookState> = RefCell::default();
    /// When each held key was last pressed. `GetAsyncKeyState` can't tell: it
    /// never learns of the presses this hook blocks.
    static DOWN: RefCell<[Option<u32>; 256]> = const { RefCell::new([None; 256]) };
}

/// Installs the hooks and runs a message loop on the current thread until
/// `WM_QUIT`. The handler runs inside the hook, so it must return quickly:
/// Windows silently removes slow hooks.
pub fn run(handler: impl FnMut(KeyPress) -> bool + 'static) -> io::Result<()> {
    STATE.with_borrow_mut(|s| s.handler = Some(Box::new(handler)));
    // SAFETY: the callbacks have the signatures Windows expects and live for the
    // whole program; MSG is plain data filled by GetMessageW.
    unsafe {
        let module = GetModuleHandleW(ptr::null());
        let keyboard = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0);
        if keyboard.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0);
        if mouse.is_null() {
            let error = io::Error::last_os_error();
            UnhookWindowsHookEx(keyboard);
            return Err(error);
        }
        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        UnhookWindowsHookEx(mouse);
        UnhookWindowsHookEx(keyboard);
    }
    Ok(())
}

fn dispatch(press: KeyPress) -> bool {
    STATE.with(|state| {
        // A re-entrant call (the handler pumping messages) passes the key through.
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        let HookState { handler, foreground } = &mut *state;
        let Some(handler) = handler else { return false };
        // SAFETY: GetForegroundWindow has no preconditions.
        let current = unsafe { GetForegroundWindow() } as usize;
        if current != *foreground {
            *foreground = current;
            // Another window: the word typed before belongs to the old one.
            handler(KeyPress {
                vk: 0,
                ctrl: false,
                alt: false,
                shift: false,
                repeat: false,
                input: Some(InputEvent::Reset),
            });
        }
        handler(press)
    })
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam as u32;
    if code == HC_ACTION as i32 {
        // SAFETY: for WH_KEYBOARD_LL, lparam points to a KBDLLHOOKSTRUCT.
        let key = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        if key.dwExtraInfo != OWN_INPUT {
            let pressed = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let repeat = DOWN.with_borrow_mut(|down| {
                let slot = &mut down[(key.vkCode & 0xFF) as usize];
                let before = std::mem::replace(slot, pressed.then_some(key.time));
                pressed && is_repeat(before, key.time)
            });
            if pressed
                && dispatch(KeyPress {
                    repeat,
                    ..translate(key)
                })
            {
                return 1;
            }
        }
    }
    // SAFETY: forwarding the unchanged arguments, as the hook contract requires.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wparam as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        // A click may move the caret, so the current word is no longer known.
        dispatch(KeyPress {
            vk: 0,
            ctrl: false,
            alt: false,
            shift: false,
            repeat: false,
            input: Some(InputEvent::Reset),
        });
    }
    // SAFETY: forwarding the unchanged arguments, as the hook contract requires.
    unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

fn is_down(vk: u16) -> bool {
    // SAFETY: GetAsyncKeyState accepts any virtual key code.
    unsafe { GetAsyncKeyState(i32::from(vk)) < 0 }
}

fn translate(key: &KBDLLHOOKSTRUCT) -> KeyPress {
    let vk = key.vkCode as u16;
    let (ctrl, alt, shift) = (is_down(VK_CONTROL), is_down(VK_MENU), is_down(VK_SHIFT));
    let input = match vk {
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU
        | VK_RMENU | VK_CAPITAL => None,
        _ if ctrl || alt => Some(InputEvent::Reset),
        VK_BACK => Some(InputEvent::Backspace),
        VK_SPACE => Some(InputEvent::Char(' ')),
        // Key codes injected as Unicode (on-screen keyboards, other tools).
        VK_PACKET => char::from_u32(key.scanCode).map(InputEvent::Char),
        _ => Some(typed_char(key, shift).map_or(InputEvent::Reset, InputEvent::Char)),
    };
    KeyPress {
        vk: key.vkCode,
        ctrl,
        alt,
        shift,
        repeat: false,
        input,
    }
}

/// The character this key produces with the focused window's layout.
fn typed_char(key: &KBDLLHOOKSTRUCT, shift: bool) -> Option<char> {
    let mut state = [0u8; 256];
    if shift {
        state[usize::from(VK_SHIFT)] = 0x80;
    }
    let mut buffer = [0u16; 4];
    // SAFETY: the buffers match the sizes passed to the functions.
    let written = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), ptr::null_mut());
        ToUnicodeEx(
            key.vkCode,
            key.scanCode,
            state.as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            KEEP_KEYBOARD_STATE,
            GetKeyboardLayout(thread),
        )
    };
    // Matching ignores case, so Caps Lock needs no special handling.
    let c = char::from_u32(u32::from(buffer[0]))?;
    (written == 1 && !c.is_control()).then_some(c)
}
