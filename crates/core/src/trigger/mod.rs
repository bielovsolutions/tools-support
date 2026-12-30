// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Text triggers: file format, response templates and the matching engine.

mod compare;
mod engine;
mod file;
mod template;

pub use compare::{Change, ChangeKind, Duplicate, diff, duplicates};
pub use engine::{Decision, Engine, Expansion};
pub use file::{ParsedFile, is_valid_response, is_valid_word, parse, serialize};
pub use template::{Contacts, Gender, TemplateError, from_lines, render, to_lines};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub word: String,
    /// Raw template, see [`render`].
    pub response: String,
    pub category: Option<String>,
}

/// Which set wins when both contain the same word.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    Base,
    #[default]
    Custom,
}
