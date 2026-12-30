// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Comparing trigger sets: duplicates between them and what an update changes.

use super::Trigger;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// A word present in both sets with different answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Duplicate {
    pub word: String,
    pub base: String,
    pub custom: String,
}

pub fn duplicates(base: &[Trigger], custom: &[Trigger]) -> Vec<Duplicate> {
    let base = by_word(base);
    by_word(custom)
        .into_iter()
        .filter_map(|(word, custom)| {
            let base = *base.get(&word)?;
            (base != custom).then(|| Duplicate {
                word,
                base: base.to_owned(),
                custom: custom.to_owned(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub word: String,
    pub kind: ChangeKind,
}

pub fn diff(old: &[Trigger], new: &[Trigger]) -> Vec<Change> {
    let (old, new) = (by_word(old), by_word(new));
    let mut changes: Vec<Change> = new
        .iter()
        .filter_map(|(word, response)| {
            let kind = match old.get(word) {
                None => ChangeKind::Added,
                Some(before) if before != response => ChangeKind::Changed,
                Some(_) => return None,
            };
            Some(Change {
                word: word.clone(),
                kind,
            })
        })
        .collect();
    let removed = old.keys().filter(|word| !new.contains_key(*word));
    changes.extend(removed.map(|word| Change {
        word: word.clone(),
        kind: ChangeKind::Removed,
    }));
    changes
}

/// Sorted by word so the UI lists are stable. Later lines win, as in the engine.
fn by_word(triggers: &[Trigger]) -> BTreeMap<String, &str> {
    let last: HashMap<String, &str> = triggers
        .iter()
        .map(|t| (t.word.to_lowercase(), t.response.as_str()))
        .collect();
    last.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(pairs: &[(&str, &str)]) -> Vec<Trigger> {
        pairs
            .iter()
            .map(|(word, response)| Trigger {
                word: (*word).into(),
                response: (*response).into(),
                category: None,
            })
            .collect()
    }

    #[test]
    fn finds_conflicting_answers_and_changes() {
        let base = set(&[("a", "1"), ("b", "2"), ("c", "3")]);
        let other = set(&[("A", "9"), ("b", "2"), ("d", "4")]);
        let found = duplicates(&base, &other);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].word, "a");

        let kinds: Vec<_> = diff(&base, &other)
            .into_iter()
            .map(|c| (c.word, c.kind))
            .collect();
        assert_eq!(
            kinds,
            vec![
                ("a".to_owned(), ChangeKind::Changed),
                ("d".to_owned(), ChangeKind::Added),
                ("c".to_owned(), ChangeKind::Removed),
            ]
        );
    }
}
