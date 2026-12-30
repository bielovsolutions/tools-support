// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Windows integration: the global keyboard hook, text injection and window info.
#![cfg(windows)]

pub mod blur;
mod clipboard;
pub mod inject;
pub mod keyboard;
pub mod process;
pub mod secret;
pub mod window;

/// Tag on the input we generate ourselves, so the hook never reacts to it.
const OWN_INPUT: usize = 0x5453_5550;
