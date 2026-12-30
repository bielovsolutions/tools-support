// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Domain logic of Tools Support. Pure Rust: everything here is testable on any OS.

#![forbid(unsafe_code)]

pub mod api;
pub mod backup;
pub mod i18n;
pub mod input;
pub mod keys;
pub mod overlay;
pub mod rules;
pub mod settings;
pub mod storage;
pub mod team;
pub mod tickets;
pub mod trigger;
