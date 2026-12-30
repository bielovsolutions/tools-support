// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Response templates.
//!
//! | token           | meaning                               |
//! |-----------------|---------------------------------------|
//! | `{rep}`         | nothing: from older files, where only |
//! |                 | such triggers counted a ticket        |
//! | `{space}`       | a space                               |
//! | `{Enter}`       | press Enter                           |
//! | `{line}`        | a new line, typed as Shift+Enter      |
//! | `{delay N}`     | wait N milliseconds                   |
//! | `{left N}`      | move the caret N characters left      |
//! | `{F1}`..`{F12}` | press a function key                  |
//! | `{a\|b}`        | male or female wording                |
//! | `%name%` etc.   | contacts from the settings            |
//!
//! Anything else in braces is typed as is.

use crate::i18n::trf;
use crate::input::{Action, Key};
use serde::{Deserialize, Serialize};

/// Upper bounds protect against a typo in a trigger file freezing the input.
const MAX_DELAY_MS: u64 = 10_000;
const MAX_LEFT: u32 = 500;
/// All pauses of one answer together.
const MAX_TOTAL_DELAY_MS: u64 = 15_000;

/// A trigger is one line of its file, so a line break inside an answer is a token.
const NEW_LINE: &str = "{line}";

/// The answer as it is edited, with real line breaks.
pub fn to_lines(response: &str) -> String {
    response.replace(NEW_LINE, "\n")
}

/// The answer as it is stored.
pub fn from_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace(['\r', '\n'], NEW_LINE)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gender {
    #[default]
    Male,
    Female,
}

/// Values of the `%…%` variables, edited by the user in the settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contacts {
    /// The person's own name, `%name%`.
    pub name: String,
    /// Their work contact, `%contact%`.
    pub contact: String,
    /// The team lead's contact, `%lead%`.
    pub lead: String,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TemplateError {
    /// The variable is used by the template but not filled in.
    #[error("{}", trf!("переменная %{}% не заполнена", .0))]
    MissingVariable(&'static str),
}

pub fn render(template: &str, gender: Gender, contacts: &Contacts) -> Result<Vec<Action>, TemplateError> {
    let text = substitute(template, contacts)?;
    let mut actions = Vec::new();
    let mut buffer = String::new();
    let mut delay_left = MAX_TOTAL_DELAY_MS;
    let mut rest = text.as_str();

    while let Some(open) = rest.find('{') {
        buffer.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            rest = &rest[open..];
            break;
        };
        let token = &after[..close];
        match parse_token(token, gender) {
            Token::Text(t) => buffer.push_str(t),
            Token::Action(mut action, repeat) => {
                if let Action::DelayMs(ms) = &mut action {
                    *ms = (*ms).min(delay_left);
                    delay_left -= *ms;
                }
                flush(&mut buffer, &mut actions);
                actions.extend(std::iter::repeat_n(action, repeat as usize));
            }
            Token::Unknown => buffer.push_str(&rest[open..open + close + 2]),
        }
        rest = &after[close + 1..];
    }
    buffer.push_str(rest);
    flush(&mut buffer, &mut actions);
    Ok(actions)
}

fn flush(buffer: &mut String, actions: &mut Vec<Action>) {
    // A stray CR or other control character could act as Enter in some programs.
    buffer.retain(|c| !c.is_control());
    if !buffer.is_empty() {
        actions.push(Action::Text(std::mem::take(buffer)));
    }
}

enum Token<'a> {
    Text(&'a str),
    Action(Action, u32),
    Unknown,
}

fn parse_token(token: &str, gender: Gender) -> Token<'_> {
    if let Some((male, female)) = token.split_once('|') {
        return Token::Text(match gender {
            Gender::Male => male,
            Gender::Female => female,
        });
    }
    let (name, arg) = token.split_once(' ').unwrap_or((token, ""));
    let number = arg.trim().parse::<u64>();
    match (name.to_ascii_lowercase().as_str(), number) {
        ("rep", _) => Token::Text(""),
        ("space", _) => Token::Text(" "),
        ("line", _) => Token::Action(Action::Key(Key::NewLine), 1),
        ("enter", _) => Token::Action(Action::Key(Key::Enter), 1),
        ("delay", Ok(ms)) => Token::Action(Action::DelayMs(ms.min(MAX_DELAY_MS)), 1),
        ("left", Ok(n)) => Token::Action(Action::Key(Key::Left), n.min(u64::from(MAX_LEFT)) as u32),
        (key, _) => match key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            Some(n @ 1..=12) => Token::Action(Action::Key(Key::F(n)), 1),
            _ => Token::Unknown,
        },
    }
}

fn substitute(template: &str, contacts: &Contacts) -> Result<String, TemplateError> {
    let variables = [
        ("name", &contacts.name),
        ("contact", &contacts.contact),
        ("lead", &contacts.lead),
    ];
    let mut text = template.to_owned();
    for (name, value) in variables {
        let placeholder = format!("%{name}%");
        if text.contains(&placeholder) {
            if value.trim().is_empty() {
                return Err(TemplateError::MissingVariable(name));
            }
            // Braces are stripped so a contact can never inject a command.
            text = text.replace(&placeholder, &value.replace(['{', '}'], ""));
        }
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Action {
        Action::Text(s.into())
    }

    #[test]
    fn renders_commands_in_order() {
        let actions = render(
            "Hi{space}there{rep}{Enter}{delay 50}{left 2}",
            Gender::Male,
            &Contacts::default(),
        );
        assert_eq!(
            actions.unwrap(),
            vec![
                text("Hi there"),
                Action::Key(Key::Enter),
                Action::DelayMs(50),
                Action::Key(Key::Left),
                Action::Key(Key::Left),
            ]
        );
    }

    #[test]
    fn a_line_break_survives_the_file_and_does_not_send() {
        let stored = from_lines("Hi\r\nthere\n");
        assert_eq!(stored, "Hi{line}there{line}");
        assert_eq!(to_lines(&stored), "Hi\nthere\n");
        assert_eq!(
            render(&stored, Gender::Male, &Contacts::default()).unwrap(),
            vec![
                text("Hi"),
                Action::Key(Key::NewLine),
                text("there"),
                Action::Key(Key::NewLine),
            ]
        );
    }

    #[test]
    fn picks_gender_and_keeps_unknown_braces() {
        let actions = render("Я {понял|поняла} {это} {", Gender::Female, &Contacts::default());
        assert_eq!(actions.unwrap(), vec![text("Я поняла {это} {")]);
    }

    #[test]
    fn caps_pauses_and_drops_control_characters() {
        let template = format!("a\rb{}", "{delay 10000}".repeat(3));
        let actions = render(&template, Gender::Male, &Contacts::default()).unwrap();
        assert_eq!(
            actions,
            vec![
                text("ab"),
                Action::DelayMs(10_000),
                Action::DelayMs(5_000),
                Action::DelayMs(0)
            ]
        );
    }

    #[test]
    fn empty_contact_is_an_error() {
        let result = render("Меня зовут %name%", Gender::Male, &Contacts::default());
        assert_eq!(result, Err(TemplateError::MissingVariable("name")));
    }
}
