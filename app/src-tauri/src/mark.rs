// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The developer's line in the tray menu. Stored masked, so a plain text search
//! of the sources or of the program does not turn it up.

use std::hint::black_box;
use ts_core::i18n::{self, Language};

const MASK: u8 = 0x5A;
pub const ID: &str = "mark";
const LABEL: [u8; 39] = [
    0x8a, 0xfa, 0x8a, 0xea, 0x8a, 0xed, 0x8b, 0xda, 0x8a, 0xea, 0x8a, 0xeb, 0x8a, 0xe4, 0x8b, 0xd8, 0x8a,
    0xea, 0x8a, 0xe7, 0x8a, 0xe4, 0x7a, 0x18, 0x33, 0x3f, 0x36, 0x35, 0x2c, 0x7a, 0x09, 0x35, 0x36, 0x2f,
    0x2e, 0x33, 0x35, 0x34, 0x29,
];
const LABEL_ENGLISH: [u8; 24] = [
    0x17, 0x3b, 0x3e, 0x3f, 0x7a, 0x38, 0x23, 0x7a, 0x18, 0x33, 0x3f, 0x36, 0x35, 0x2c, 0x7a, 0x09, 0x35,
    0x36, 0x2f, 0x2e, 0x33, 0x35, 0x34, 0x29,
];
const LINK: [u8; 27] = [
    0x32, 0x2e, 0x2e, 0x2a, 0x29, 0x60, 0x75, 0x75, 0x38, 0x33, 0x3f, 0x36, 0x35, 0x2c, 0x29, 0x35, 0x36,
    0x2f, 0x2e, 0x33, 0x35, 0x34, 0x29, 0x74, 0x39, 0x35, 0x37,
];

fn open_up(bytes: &[u8]) -> String {
    // `black_box` keeps the compiler from storing the result in the program.
    let plain = bytes.iter().map(|b| b ^ black_box(MASK)).collect();
    String::from_utf8(plain).unwrap_or_default()
}

pub fn label() -> String {
    match i18n::current() {
        Language::Russian => open_up(&LABEL),
        Language::English => open_up(&LABEL_ENGLISH),
    }
}

/// Opens the developer's site in the default browser.
pub fn visit() {
    let opened = std::process::Command::new(crate::commands::system_program(false))
        .arg(open_up(&LINK))
        .spawn();
    if let Err(error) = opened {
        eprintln!("tray: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmasks_to_a_line_and_a_secure_link() {
        assert_eq!(open_up(&LABEL).chars().count(), 28);
        assert!(open_up(&LABEL_ENGLISH).starts_with("Made by"));
        let link = open_up(&LINK);
        assert!(link.starts_with("https://") && link.ends_with(".com"));
    }
}
