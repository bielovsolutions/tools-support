// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Windows virtual key codes of the keys that can be bound, and their names.

use crate::settings::Hotkey;

/// Keys named the same way in `KeyboardEvent.code` and on the key cap.
/// <https://learn.microsoft.com/en-us/windows/win32/inputdev/virtual-key-codes>
const NAMED: [(&str, u32, &str); 26] = [
    ("Space", 0x20, "Space"),
    ("Tab", 0x09, "Tab"),
    ("Backspace", 0x08, "Backspace"),
    ("CapsLock", 0x14, "Caps Lock"),
    ("Insert", 0x2D, "Insert"),
    ("Home", 0x24, "Home"),
    ("End", 0x23, "End"),
    ("PageUp", 0x21, "Page Up"),
    ("PageDown", 0x22, "Page Down"),
    ("ArrowLeft", 0x25, "←"),
    ("ArrowUp", 0x26, "↑"),
    ("ArrowRight", 0x27, "→"),
    ("ArrowDown", 0x28, "↓"),
    ("Backquote", 0xC0, "`"),
    ("Minus", 0xBD, "-"),
    ("Equal", 0xBB, "="),
    ("BracketLeft", 0xDB, "["),
    ("BracketRight", 0xDD, "]"),
    ("Backslash", 0xDC, "\\"),
    ("Semicolon", 0xBA, ";"),
    ("Quote", 0xDE, "'"),
    ("Comma", 0xBC, ","),
    ("Period", 0xBE, "."),
    ("Slash", 0xBF, "/"),
    ("NumpadAdd", 0x6B, "Num +"),
    ("NumpadSubtract", 0x6D, "Num −"),
];

const F1: u32 = 0x70;
const NUMPAD0: u32 = 0x60;

/// The key code for a `KeyboardEvent.code`, or `None` for keys that cannot be
/// bound: modifiers, Enter, Escape and Delete (they control the recording).
pub fn vk_from_code(code: &str) -> Option<u32> {
    let one_byte = |prefix: &str| {
        code.strip_prefix(prefix)
            .filter(|r| r.len() == 1)
            .map(|r| r.as_bytes()[0])
    };
    if let Some(letter) = one_byte("Key") {
        return letter.is_ascii_uppercase().then(|| u32::from(letter));
    }
    if let Some(digit) = one_byte("Digit") {
        return digit.is_ascii_digit().then(|| u32::from(digit));
    }
    if let Some(digit) = one_byte("Numpad") {
        return digit.is_ascii_digit().then(|| NUMPAD0 + u32::from(digit - b'0'));
    }
    if let Some(number) = code.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=12).contains(&number).then(|| F1 + number - 1);
    }
    NAMED
        .iter()
        .find(|(name, ..)| *name == code)
        .map(|&(_, vk, _)| vk)
}

/// Whether binding this takes a key away from ordinary typing: a letter, a digit, a
/// sign, Space, Backspace or Tab without Ctrl or Alt.
pub fn stops_typing(hotkey: Hotkey) -> bool {
    !hotkey.ctrl
        && !hotkey.alt
        && matches!(hotkey.key, 0x08 | 0x09 | 0x20 | 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6F | 0xBA..=0xDE)
}

pub fn is_bindable(vk: u32) -> bool {
    !name(vk).starts_with('#')
}

pub fn name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x60..=0x69 => format!("Num {}", vk - NUMPAD0),
        0x70..=0x7B => format!("F{}", vk - F1 + 1),
        _ => NAMED
            .iter()
            .find(|&&(_, code, _)| code == vk)
            .map_or_else(|| format!("#{vk}"), |&(.., label)| label.to_owned()),
    }
}

/// `Alt + Z`.
pub fn label(hotkey: Hotkey) -> String {
    let mut parts = Vec::new();
    for (on, text) in [
        (hotkey.ctrl, "Ctrl"),
        (hotkey.alt, "Alt"),
        (hotkey.shift, "Shift"),
    ] {
        if on {
            parts.push(text.to_owned());
        }
    }
    parts.push(name(hotkey.key));
    parts.join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_codes_round_trip_to_names() {
        for (code, shown) in [
            ("KeyZ", "Z"),
            ("Digit7", "7"),
            ("Numpad0", "Num 0"),
            ("F12", "F12"),
            ("Comma", ","),
        ] {
            assert_eq!(name(vk_from_code(code).unwrap()), shown, "{code}");
        }
        for code in ["Enter", "Escape", "Delete", "ShiftLeft", "F13", "Keyboard", "Fn"] {
            assert_eq!(vk_from_code(code), None, "{code}");
        }
        assert_eq!(
            label(Hotkey {
                alt: true,
                ..Hotkey::plain(0x5A)
            }),
            "Alt + Z"
        );
    }

    #[test]
    fn typing_keys_are_told_from_the_others() {
        let plain = |code| Hotkey::plain(vk_from_code(code).unwrap());
        for code in ["KeyA", "Digit1", "Space", "Comma", "Numpad5"] {
            assert!(stops_typing(plain(code)), "{code}");
            assert!(
                !stops_typing(Hotkey {
                    ctrl: true,
                    ..plain(code)
                }),
                "{code}"
            );
        }
        for code in ["F6", "Insert", "PageUp"] {
            assert!(!stops_typing(plain(code)), "{code}");
        }
    }
}
