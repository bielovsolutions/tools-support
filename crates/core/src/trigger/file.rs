// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Trigger file format, compatible with `AutoHotkey` hotstrings:
//!
//! ```text
//! ; [Greetings]        <- optional category for the lines below
//! :?:.hi::Hello!
//! ```

use super::Trigger;
use super::engine::MAX_WORD;

/// Far longer than any chat accepts. Typing cannot be interrupted, so a longer
/// line from a shared file would take over the keyboard.
pub const MAX_RESPONSE: usize = 2000;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ParsedFile {
    pub triggers: Vec<Trigger>,
    /// 1-based numbers of lines that were skipped, so the UI can report them.
    pub broken_lines: Vec<usize>,
}

pub fn parse(source: &str) -> ParsedFile {
    let mut parsed = ParsedFile::default();
    let mut category = None;

    // Windows Notepad may prepend a byte order mark.
    for (index, line) in source.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix(';') {
            let comment = comment.trim();
            if let Some(name) = comment.strip_prefix('[').and_then(|c| c.strip_suffix(']')) {
                category = Some(name.to_owned());
            }
            continue;
        }
        match line.strip_prefix(":?:").and_then(|rest| rest.split_once("::")) {
            Some((word, response)) if is_valid_word(word) && is_valid_response(response) => {
                parsed.triggers.push(Trigger {
                    word: word.to_owned(),
                    response: response.to_owned(),
                    category: category.clone(),
                });
            }
            _ => parsed.broken_lines.push(index + 1),
        }
    }
    parsed
}

/// One word that survives a round trip through the `:?:word::response` line.
pub fn is_valid_word(word: &str) -> bool {
    !word.is_empty()
        && word.chars().count() <= MAX_WORD
        && !word.chars().any(|c| c.is_whitespace() || c.is_control())
        && !word.contains("::")
        && !word.ends_with(':')
}

pub fn is_valid_response(response: &str) -> bool {
    !response.trim().is_empty()
        && response.chars().count() <= MAX_RESPONSE
        && !response.contains(['\n', '\r'])
}

pub fn serialize(triggers: &[Trigger]) -> String {
    let mut out = String::new();
    let mut category: Option<&str> = None;
    // Uncategorised triggers go first: the format has no "end of category" marker.
    let mut ordered: Vec<&Trigger> = triggers.iter().collect();
    ordered.sort_by_key(|t| t.category.clone());

    for trigger in ordered {
        if trigger.category.as_deref() != category {
            category = trigger.category.as_deref();
            if let Some(name) = category {
                out.push_str(&format!("; [{name}]\n"));
            }
        }
        out.push_str(&format!(":?:{}::{}\n", trigger.word, trigger.response));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_categories_and_reports_broken_lines() {
        let parsed = parse("\u{feff}:?:.a::A\r\n; [Hello]\n:?:.b::B::C\nnonsense\n:?:two words::x\n");
        assert_eq!(parsed.broken_lines, vec![4, 5]);
        assert_eq!(parsed.triggers.len(), 2);
        assert_eq!(parsed.triggers[0].category, None);
        assert_eq!(parsed.triggers[1].response, "B::C");
        assert_eq!(parsed.triggers[1].category.as_deref(), Some("Hello"));
    }

    #[test]
    fn rejects_words_and_answers_that_would_not_survive_or_never_end() {
        let long = "x".repeat(MAX_RESPONSE + 1);
        let parsed = parse(&format!(":?:{}::c\n:?:.d::{long}\n:?:.e::ok\n", "w".repeat(65)));
        assert_eq!(parsed.broken_lines, vec![1, 2]);
        assert_eq!(parsed.triggers.len(), 1);
        // These would be split at a different place when read back.
        assert!(!is_valid_word("a::b") && !is_valid_word("a:"));
    }

    #[test]
    fn serialize_round_trips() {
        let source = ":?:.a::A\n; [Hello]\n:?:.b::B\n";
        assert_eq!(serialize(&parse(source).triggers), source);
    }
}
