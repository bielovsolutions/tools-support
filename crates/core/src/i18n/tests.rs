// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::*;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn values_go_to_their_places() {
    assert_eq!(fill("{} of {}", &[&1, &"two"]), "1 of two");
    assert_eq!(fill("{1} of {0}", &[&1, &"two"]), "two of 1");
    assert_eq!(fill("press {Enter}, then {}", &[&5]), "press {Enter}, then 5");
    assert_eq!(fill("{} and {", &[&"{}"]), "{} and {");
}

#[test]
fn words_agree_with_numbers() {
    let russian = |n| form("тикет|тикета|тикетов", n);
    assert_eq!(
        [1, 2, 5, 11, 21, 112].map(russian),
        ["тикет", "тикета", "тикетов", "тикетов", "тикет", "тикетов"]
    );
    let english = |n| form("ticket|tickets", n);
    assert_eq!(
        [0, 1, 2, 21].map(english),
        ["tickets", "ticket", "tickets", "tickets"]
    );
}

#[test]
fn a_note_is_not_shown() {
    assert_eq!(tr("День#дата"), "День");
}

fn is_russian(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё'))
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// String literals of a source file, without comments and tests.
fn literals(source: &str) -> Vec<String> {
    let source = source.split("#[cfg(test)]\nmod").next().unwrap_or_default();
    let mut chars = source.chars().peekable();
    let mut found = Vec::new();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                chars.by_ref().find(|c| *c == '\n');
            }
            // A quote as a character: '"'.
            '\'' if chars.peek() == Some(&'"') => {
                chars.next();
            }
            '"' => {
                let mut text = String::new();
                while let Some(c) = chars.next().filter(|c| *c != '"') {
                    match (c, chars.peek()) {
                        ('\\', Some('\n')) => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                        ('\\', _) => text.push(match chars.next() {
                            Some('n') => '\n',
                            other => other.unwrap_or_default(),
                        }),
                        _ => text.push(c),
                    }
                }
                found.push(text);
            }
            _ => {}
        }
    }
    found
}

/// Every Russian text of the app has an English line, and every line is used.
#[test]
fn nothing_is_left_untranslated() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in [
        "app/ui/src",
        "app/src-tauri/src",
        "crates/core/src",
        "crates/platform/src",
    ] {
        sources(&root.join(dir), &mut files);
    }
    let used: BTreeSet<String> = files
        .iter()
        .filter(|path| !path.ends_with("tests.rs") && !path.components().any(|c| c.as_os_str() == "i18n"))
        .flat_map(|path| literals(&fs::read_to_string(path).unwrap()))
        .filter(|text| is_russian(text))
        .collect();
    let translated: BTreeSet<String> = en::LINES.iter().map(|(ru, _)| (*ru).to_owned()).collect();
    let missing: Vec<_> = used.difference(&translated).collect();
    let unused: Vec<_> = translated.difference(&used).collect();
    assert!(missing.is_empty(), "no English line: {missing:#?}");
    assert!(unused.is_empty(), "not in the sources any more: {unused:#?}");
    assert_eq!(translated.len(), en::LINES.len(), "a line is there twice");
}

#[test]
fn lines_have_the_same_places_and_forms() {
    let places = |text: &str| text.matches("{}").count();
    for (russian, english) in en::LINES {
        assert!(!is_russian(english), "{english}");
        assert_eq!(places(russian), places(english), "{russian}");
        let forms = (russian.split('|').count(), english.split('|').count());
        assert!(matches!(forms, (1, 1) | (2, 2) | (3, 2)), "{russian}");
        // A space at the edge joins the text to the next one.
        assert_eq!(russian.starts_with(' '), english.starts_with(' '), "{russian}");
        assert_eq!(russian.ends_with(' '), english.ends_with(' '), "{russian}");
    }
}
