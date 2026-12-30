// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The two languages of the app. The Russian text is the key, as in gettext, so
//! the code reads without a table; `en.rs` holds the English lines. A missing line
//! falls back to Russian, and a test checks that none is missing.

mod en;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub use crate::trf;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[default]
    Russian,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::Russian, Self::English];

    /// In the language itself, so it can be found whatever the current one is.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Russian => "Русский",
            Self::English => "English",
        }
    }
}

/// One language per process: every window and the tray speak the same.
static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set(language: Language) {
    ENGLISH.store(language == Language::English, Ordering::Relaxed);
}

pub fn current() -> Language {
    if ENGLISH.load(Ordering::Relaxed) {
        Language::English
    } else {
        Language::Russian
    }
}

/// The text in the current language. A word that needs two translations gets a note
/// after `#`, which is never shown: `"День#дата"` is a day, `"День"` an afternoon.
pub fn tr(russian: &str) -> &str {
    static LINES: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let shown = russian.split_once('#').map_or(russian, |(text, _)| text);
    if current() == Language::Russian {
        return shown;
    }
    LINES
        .get_or_init(|| en::LINES.iter().copied().collect())
        .get(russian)
        .copied()
        .unwrap_or(shown)
}

/// `format!` in the current language: `trf!("осталось {}", left)`. A translation
/// that needs another order numbers its places: `{1} of {0}`.
#[macro_export]
macro_rules! trf {
    ($text:literal $(, $value:expr)* $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($text), &[$(&$value),*])
    };
}

/// Puts the values into the places of the text. Braces that are not a place, such as
/// the `{Enter}` of a trigger, stay as they are.
pub fn fill(text: &str, values: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    let mut next = 0;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let place = rest.find('}').map(|close| (&rest[1..close], close + 1));
        let value = place.and_then(|(name, end)| {
            let index = if name.is_empty() { next } else { name.parse().ok()? };
            values.get(index).map(|value| (value, end))
        });
        if let Some((value, end)) = value {
            next += 1;
            out.push_str(&value.to_string());
            rest = &rest[end..];
        } else {
            out.push('{');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// The form of a word that agrees with a number, from `"тикет|тикета|тикетов"`.
pub fn plural(n: u64, forms: &str) -> &str {
    form(tr(forms), n)
}

/// Russian has three forms, English two.
fn form(forms: &str, n: u64) -> &str {
    let index = match (forms.split('|').count(), n % 10, n % 100) {
        (2, ..) => usize::from(n != 1),
        (_, _, 11..=14) => 2,
        (_, 1, _) => 0,
        (_, 2..=4, _) => 1,
        _ => 2,
    };
    forms.split('|').nth(index).unwrap_or(forms)
}

#[cfg(test)]
mod tests;
