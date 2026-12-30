// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Decides, key by key, whether the word being typed must be replaced.
//! Only the current word is kept in memory; nothing typed is stored or logged.

use super::{Contacts, Gender, Priority, TemplateError, Trigger, render};
use crate::input::{Action, InputEvent, Key};
use std::collections::HashMap;

/// Longest word worth remembering; longer input cannot be a trigger.
pub(super) const MAX_WORD: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expansion {
    /// Characters already on screen that must be erased.
    pub erase: usize,
    /// Template of the matched trigger.
    pub response: String,
}

impl Expansion {
    /// Everything needed to replace the typed word: erase it, then type the response.
    pub fn actions(&self, gender: Gender, contacts: &Contacts) -> Result<Vec<Action>, TemplateError> {
        let mut actions = vec![Action::Key(Key::Backspace); self.erase];
        actions.extend(render(&self.response, gender, contacts)?);
        Ok(actions)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Pass,
    /// Block the current key and type the response instead.
    Expand(Expansion),
    /// The word matches but a longer trigger may follow:
    /// let the key through and call [`Engine::timeout`] after a short pause.
    Wait,
}

#[derive(Debug, Default)]
pub struct Engine {
    /// Lowercased word -> response.
    triggers: HashMap<String, String>,
    word: String,
    /// Fire without waiting for a space.
    instant: bool,
}

impl Engine {
    /// Replaces the active set. Pass an empty slice for a disabled set.
    pub fn load(&mut self, base: &[Trigger], custom: &[Trigger], priority: Priority) {
        let (weak, strong) = match priority {
            Priority::Base => (custom, base),
            Priority::Custom => (base, custom),
        };
        self.triggers = weak
            .iter()
            .chain(strong)
            .map(|t| (t.word.to_lowercase(), t.response.clone()))
            .collect();
        self.word.clear();
    }

    pub fn set_instant(&mut self, instant: bool) {
        self.instant = instant;
    }

    pub fn handle(&mut self, event: InputEvent) -> Decision {
        match event {
            InputEvent::Reset => self.word.clear(),
            InputEvent::Backspace => {
                self.word.pop();
            }
            InputEvent::Char(c) if c.is_whitespace() => {
                let found = (c == ' ').then(|| self.find()).flatten();
                self.word.clear();
                if let Some(expansion) = found {
                    return Decision::Expand(expansion);
                }
            }
            InputEvent::Char(c) => {
                if self.word.chars().count() >= MAX_WORD {
                    self.word.remove(0);
                }
                self.word.extend(c.to_lowercase());
                if self.instant {
                    return self.instant_decision();
                }
            }
        }
        Decision::Pass
    }

    /// The pause after [`Decision::Wait`] ran out: every character is on screen.
    pub fn timeout(&mut self) -> Option<Expansion> {
        let found = self.find();
        if found.is_some() {
            self.word.clear();
        }
        found
    }

    fn instant_decision(&mut self) -> Decision {
        let Some(mut expansion) = self.find() else {
            return Decision::Pass;
        };
        let longer_exists = self
            .triggers
            .keys()
            .any(|k| k.len() > self.word.len() && k.starts_with(&self.word));
        if longer_exists {
            return Decision::Wait;
        }
        // The last character is blocked, so it never appears on screen.
        expansion.erase -= 1;
        self.word.clear();
        Decision::Expand(expansion)
    }

    /// Exact word match; triggers starting with punctuation (".hi") also match
    /// right after other text.
    fn find(&self) -> Option<Expansion> {
        self.word
            .char_indices()
            .find_map(|(start, first)| {
                let tail = &self.word[start..];
                let allowed = start == 0 || !first.is_alphanumeric();
                allowed
                    .then(|| self.triggers.get(tail).map(|r| (tail, r)))
                    .flatten()
            })
            .map(|(tail, response)| Expansion {
                erase: tail.chars().count(),
                response: response.clone(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger(word: &str, response: &str) -> Trigger {
        Trigger {
            word: word.into(),
            response: response.into(),
            category: None,
        }
    }

    fn engine(words: &[(&str, &str)]) -> Engine {
        let mut engine = Engine::default();
        let triggers: Vec<_> = words.iter().map(|(w, r)| trigger(w, r)).collect();
        engine.load(&triggers, &[], Priority::Custom);
        engine
    }

    fn type_text(engine: &mut Engine, text: &str) -> Decision {
        text.chars()
            .map(|c| engine.handle(InputEvent::Char(c)))
            .last()
            .unwrap_or(Decision::Pass)
    }

    fn expand(erase: usize, response: &str) -> Decision {
        Decision::Expand(Expansion {
            erase,
            response: response.into(),
        })
    }

    #[test]
    fn space_fires_cyrillic_trigger_in_any_case() {
        let mut e = engine(&[(".ку", "Здравствуйте")]);
        assert_eq!(type_text(&mut e, ".КУ "), expand(3, "Здравствуйте"));
    }

    #[test]
    fn punctuation_trigger_matches_after_text_but_plain_word_does_not() {
        let mut e = engine(&[(".hi", "A"), ("no", "B")]);
        assert_eq!(type_text(&mut e, "ok.hi "), expand(3, "A"));
        assert_eq!(type_text(&mut e, "nono "), Decision::Pass);
    }

    #[test]
    fn backspace_corrects_and_reset_forgets() {
        let mut e = engine(&[("ab", "X")]);
        type_text(&mut e, "ac");
        e.handle(InputEvent::Backspace);
        assert_eq!(type_text(&mut e, "b "), expand(2, "X"));
        type_text(&mut e, "a");
        e.handle(InputEvent::Reset);
        assert_eq!(type_text(&mut e, "b "), Decision::Pass);
    }

    #[test]
    fn instant_mode_blocks_last_key_or_waits_for_longer_word() {
        let mut e = engine(&[(".a", "short"), (".ab", "long"), (".z", "Z")]);
        e.set_instant(true);
        assert_eq!(type_text(&mut e, ".z"), expand(1, "Z"));
        assert_eq!(type_text(&mut e, ".a"), Decision::Wait);
        assert_eq!(
            e.timeout(),
            Some(Expansion {
                erase: 2,
                response: "short".into()
            })
        );
        assert_eq!(type_text(&mut e, ".ab"), expand(2, "long"));
    }

    #[test]
    fn priority_decides_between_sets() {
        let base = [trigger("x", "base")];
        let custom = [trigger("x", "custom")];
        let mut e = Engine::default();
        e.load(&base, &custom, Priority::Base);
        assert_eq!(type_text(&mut e, "x "), expand(1, "base"));
        e.load(&base, &custom, Priority::Custom);
        assert_eq!(type_text(&mut e, "x "), expand(1, "custom"));
    }
}
