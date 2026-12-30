// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Rules and regulations shown on the FAQ page. The user imports and edits them locally.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// The real book has under a thousand; more would freeze the list.
pub const MAX_RULES: usize = 5000;

/// Offered in an empty book; the user may rename or delete any of them.
pub const DEFAULT_SECTIONS: [&str; 3] = ["Общие правила", "Регламенты", "Частые вопросы"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    #[serde(default)]
    pub subsections: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub number: String,
    pub section: String,
    #[serde(default)]
    pub subsection: String,
    pub text: String,
    #[serde(default)]
    pub exception: String,
    #[serde(default)]
    /// A remark, e.g. what to do if the rule is broken.
    pub note: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleBook {
    pub updated: Option<NaiveDate>,
    pub sections: Vec<Section>,
    pub rules: Vec<Rule>,
}

/// What happens to the rules of a deleted section or subsection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orphans {
    Delete,
    /// Section and subsection to move them to; the subsection may be empty.
    MoveTo(String, String),
}

impl RuleBook {
    /// Indices of the rules that pass the filters. The query matches the number
    /// prefix or any part of the text, ignoring case.
    pub fn search(&self, query: &str, section: Option<&str>, subsection: Option<&str>) -> Vec<usize> {
        let query = query.trim().to_lowercase();
        self.rules
            .iter()
            .enumerate()
            .filter(|(_, rule)| section.is_none_or(|s| rule.section == s))
            .filter(|(_, rule)| subsection.is_none_or(|s| rule.subsection == s))
            .filter(|(_, rule)| {
                query.is_empty()
                    || rule.number.starts_with(&query)
                    || [&rule.text, &rule.exception, &rule.note]
                        .iter()
                        .any(|field| field.to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Creates the sections that imported rules refer to but the file did not list.
    pub fn fill_missing_sections(&mut self) {
        for rule in &self.rules {
            let index = if let Some(index) = self.sections.iter().position(|s| s.name == rule.section) {
                index
            } else {
                self.sections.push(Section {
                    name: rule.section.clone(),
                    subsections: Vec::new(),
                });
                self.sections.len() - 1
            };
            let section = &mut self.sections[index];
            if !rule.subsection.is_empty() && !section.subsections.contains(&rule.subsection) {
                section.subsections.push(rule.subsection.clone());
            }
        }
    }

    fn section_mut(&mut self, name: &str) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| s.name == name)
    }

    /// `false` when the name is empty or taken.
    pub fn add_section(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.sections.iter().any(|s| s.name == name) {
            return false;
        }
        self.sections.push(Section {
            name: name.to_owned(),
            subsections: Vec::new(),
        });
        true
    }

    pub fn add_subsection(&mut self, section: &str, name: &str) -> bool {
        let name = name.trim();
        match self.section_mut(section) {
            Some(s) if !name.is_empty() && !s.subsections.iter().any(|x| x == name) => {
                s.subsections.push(name.to_owned());
                true
            }
            _ => false,
        }
    }

    pub fn rename_section(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || self.sections.iter().any(|s| s.name == new) {
            return false;
        }
        let Some(section) = self.section_mut(old) else {
            return false;
        };
        section.name = new.to_owned();
        for rule in self.rules.iter_mut().filter(|r| r.section == old) {
            rule.section = new.to_owned();
        }
        true
    }

    pub fn rename_subsection(&mut self, section: &str, old: &str, new: &str) -> bool {
        let new = new.trim();
        let Some(s) = self.section_mut(section) else {
            return false;
        };
        if new.is_empty() || s.subsections.iter().any(|x| x == new) {
            return false;
        }
        let Some(name) = s.subsections.iter_mut().find(|x| *x == old) else {
            return false;
        };
        *name = new.to_owned();
        for rule in self
            .rules
            .iter_mut()
            .filter(|r| r.section == section && r.subsection == old)
        {
            rule.subsection = new.to_owned();
        }
        true
    }

    /// How many rules belong to the section, or to one of its subsections.
    pub fn count(&self, section: &str, subsection: Option<&str>) -> usize {
        self.search("", Some(section), subsection).len()
    }

    /// Deletes a section, or one subsection of it, with a choice for its rules.
    pub fn delete(&mut self, section: &str, subsection: Option<&str>, orphans: &Orphans) {
        let hit = |r: &Rule| r.section == section && subsection.is_none_or(|s| r.subsection == s);
        match orphans {
            Orphans::Delete => self.rules.retain(|r| !hit(r)),
            Orphans::MoveTo(to_section, to_subsection) => {
                for rule in self.rules.iter_mut().filter(|r| hit(r)) {
                    rule.section.clone_from(to_section);
                    rule.subsection.clone_from(to_subsection);
                }
            }
        }
        match subsection {
            Some(name) => {
                if let Some(s) = self.section_mut(section) {
                    s.subsections.retain(|x| x != name);
                }
            }
            None => self.sections.retain(|s| s.name != section),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> RuleBook {
        let rule = |number: &str, section: &str, subsection: &str, text: &str| Rule {
            number: number.into(),
            section: section.into(),
            subsection: subsection.into(),
            text: text.into(),
            ..Rule::default()
        };
        let mut book = RuleBook {
            rules: vec![
                rule("1.1", "Main", "Chat", "Be polite"),
                rule("1.2", "Main", "Tickets", "Stay polite"),
                rule("2.1", "Events", "", "Be on time"),
            ],
            ..RuleBook::default()
        };
        book.fill_missing_sections();
        book
    }

    #[test]
    fn search_filters_by_text_number_and_place() {
        let book = book();
        assert_eq!(book.search("BE ", None, None), vec![0, 2]);
        assert_eq!(book.search("1.", None, None), vec![0, 1]);
        assert_eq!(book.search("", Some("Main"), Some("Tickets")), vec![1]);
    }

    #[test]
    fn renaming_moves_the_rules_along() {
        let mut book = book();
        assert!(book.rename_section("Main", "General"));
        assert!(!book.rename_section("General", "Events"), "names stay unique");
        assert!(book.rename_subsection("General", "Chat", "Talk"));
        assert_eq!(book.count("General", Some("Talk")), 1);
        assert_eq!(book.count("Main", None), 0);
    }

    #[test]
    fn deleting_moves_or_removes_the_rules() {
        let mut book = book();
        book.delete(
            "Main",
            Some("Chat"),
            &Orphans::MoveTo("Main".into(), "Tickets".into()),
        );
        assert_eq!(book.count("Main", Some("Tickets")), 2);
        book.delete("Main", None, &Orphans::Delete);
        assert_eq!(book.rules.len(), 1);
        assert_eq!(book.sections.len(), 1);
    }
}
