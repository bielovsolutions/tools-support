// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Types text and keys into the focused window.

use crate::{OWN_INPUT, clipboard, window};
use std::{io, thread, time::Duration};
use ts_core::i18n::tr;
use ts_core::input::{Action, Key};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

/// Gives slow editors (web apps among them) time to apply the erase.
const SETTLE: Duration = Duration::from_millis(15);

/// Programs that garble typed Unicode, so their text is pasted instead. The
/// Windows 11 Notepad reads queued characters late and repeats the last one.
const PASTE_APPS: [&str; 1] = ["notepad.exe"];
/// Ctrl stays down until the target has seen the V.
const HOLD_CTRL: Duration = Duration::from_millis(30);

/// The first key fixes the window being typed into; once another one has the
/// focus, the rest must not land there.
fn same_window(target: &mut Option<isize>) -> io::Result<()> {
    let current = window::foreground();
    if *target.get_or_insert(current) == current {
        Ok(())
    } else {
        Err(io::Error::other(tr("во время ввода сменилось окно")))
    }
}

fn send_to(target: &mut Option<isize>, batch: &mut Vec<INPUT>) -> io::Result<()> {
    if batch.is_empty() {
        return Ok(());
    }
    same_window(target)?;
    send(batch)
}

/// Performs the actions in order.
/// Blocking: never call it from the keyboard hook itself.
pub fn perform(actions: &[Action]) -> io::Result<()> {
    let paste = window::foreground_process().is_some_and(|p| PASTE_APPS.contains(&p.as_str()));
    let mut batch = Vec::new();
    // Taken at the first key, after any leading pause.
    let mut target = None;
    let mut previous_was_erase = false;
    for action in actions {
        let erase = matches!(action, Action::Key(Key::Backspace));
        if previous_was_erase && !erase {
            send_to(&mut target, &mut batch)?;
            thread::sleep(SETTLE);
        }
        previous_was_erase = erase;

        match action {
            Action::Text(text) if paste => {
                send_to(&mut target, &mut batch)?;
                same_window(&mut target)?;
                clipboard::paste(text, ctrl_v)?;
            }
            Action::Text(text) => {
                for unit in text.encode_utf16() {
                    batch.push(event(0, unit, KEYEVENTF_UNICODE));
                    batch.push(event(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
            // Shift+Enter: a bare Enter would send the message in most chats.
            Action::Key(Key::NewLine) => {
                batch.push(key_event(VK_SHIFT, 0));
                press(&mut batch, VK_RETURN);
                batch.push(key_event(VK_SHIFT, KEYEVENTF_KEYUP));
            }
            Action::Key(key) => press(&mut batch, virtual_key(*key)),
            Action::DelayMs(ms) => {
                send_to(&mut target, &mut batch)?;
                thread::sleep(Duration::from_millis(*ms));
            }
        }
    }
    send_to(&mut target, &mut batch)
}

fn ctrl_v() -> io::Result<()> {
    let mut batch = vec![
        key_event(VK_CONTROL, 0),
        key_event(VK_V, 0),
        key_event(VK_V, KEYEVENTF_KEYUP),
    ];
    let pressed = send(&mut batch);
    thread::sleep(HOLD_CTRL);
    // Always release Ctrl, even if the press was rejected.
    batch.push(key_event(VK_CONTROL, KEYEVENTF_KEYUP));
    pressed.and(send(&mut batch))
}

fn virtual_key(key: Key) -> VIRTUAL_KEY {
    match key {
        Key::Backspace => VK_BACK,
        Key::Enter | Key::NewLine => VK_RETURN,
        Key::Left => VK_LEFT,
        Key::F(n) => VK_F1 + u16::from(n.clamp(1, 12) - 1),
    }
}

fn press(batch: &mut Vec<INPUT>, vk: VIRTUAL_KEY) {
    let extended = if vk == VK_LEFT { KEYEVENTF_EXTENDEDKEY } else { 0 };
    batch.push(key_event(vk, extended));
    batch.push(key_event(vk, extended | KEYEVENTF_KEYUP));
}

/// Some programs read scan codes, so send both.
fn key_event(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    // SAFETY: MapVirtualKeyW accepts any virtual key code.
    let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
    event(vk, scan, flags)
}

fn event(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_INPUT,
            },
        },
    }
}

fn send(batch: &mut Vec<INPUT>) -> io::Result<()> {
    if batch.is_empty() {
        return Ok(());
    }
    // SAFETY: the pointer, length and element size describe `batch`.
    let sent = unsafe { SendInput(batch.len() as u32, batch.as_ptr(), size_of::<INPUT>() as i32) };
    let complete = sent as usize == batch.len();
    batch.clear();
    // Windows rejects input aimed at a window with higher privileges.
    if complete {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
