// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! `ToolsSupport.exe lead`: a few questions in a console, then the token of the very
//! first lead. Everyone else gets theirs in the app.

use crate::{net, store};
use chrono::Utc;
use std::env;
use std::io::{self, BufRead, Write};
use std::path::Path;
use ts_core::i18n::{self, tr, trf};
use ts_core::settings::Settings;
use ts_core::storage;
use ts_core::team::UNUSED_DAYS;

const ARGUMENT: &str = "lead";

pub fn asked_for() -> bool {
    env::args().nth(1).is_some_and(|argument| argument == ARGUMENT)
}

/// The exit code, for `lead.cmd`: 0 opens the app, 2 leaves the message on the screen.
pub fn run() -> i32 {
    let Some(dir) = dirs::data_dir().map(|dir| dir.join("ToolsSupport")) else {
        return 2;
    };
    let settings: Settings = storage::load(&dir.join("settings.json")).unwrap_or_default();
    i18n::set(settings.language);
    match talk(&dir, &mut io::stdin().lock(), &mut io::stdout()) {
        Ok(true) => 0,
        Ok(false) => 1,
        Err(error) => {
            eprintln!("{error}");
            2
        }
    }
}

/// An answer to a question. `None` when there is nobody to answer.
fn ask(question: &str, input: &mut impl BufRead, output: &mut impl Write) -> io::Result<Option<String>> {
    write!(output, "{question}: ")?;
    output.flush()?;
    let mut line = String::new();
    let read = input.read_line(&mut line)?;
    Ok((read > 0).then(|| line.trim_matches(['\u{feff}', ' ', '\r', '\n', '\t']).to_owned()))
}

fn talk(dir: &Path, input: &mut impl BufRead, output: &mut impl Write) -> io::Result<bool> {
    let server = net::read_address().map_err(io::Error::other)?;
    writeln!(output, "\nTools Support\n")?;
    writeln!(output, "  lead   {}", tr("токен первого руководителя"))?;
    writeln!(output, "  exit   {}\n", tr("закрыть"))?;
    loop {
        let Some(command) = ask(tr("Команда#консоль"), input, output)? else {
            return Ok(false);
        };
        match command.to_lowercase().as_str() {
            "exit" => return Ok(false),
            "lead" => {}
            _ => continue,
        }
        let mut answers = Vec::new();
        for question in [tr("Имя"), tr("Фамилия")] {
            let Some(answer) = ask(question, input, output)? else {
                return Ok(false);
            };
            answers.push(answer);
        }
        let name = answers.join(" ");
        let made = match &server {
            None => store::first_lead(dir, &name, Utc::now()).map_err(|e| e.to_string()),
            Some(address) => {
                let Some(code) = ask(tr("Код установки сервера"), input, output)? else {
                    return Ok(false);
                };
                net::Server::new(address.clone())
                    .first_lead(&code, &name)
                    .map_err(|e| e.to_string())
            }
        };
        match made {
            Ok(token) => {
                writeln!(output, "\n{}:\n\n  {token}\n", tr("Ваш токен"))?;
                let hint = trf!(
                    "Скопируйте его и вставьте на экране входа. Войти нужно за {} дней.",
                    UNUSED_DAYS
                );
                writeln!(output, "{hint}\n")?;
                ask(tr("Нажмите Enter, чтобы открыть приложение"), input, output)?;
                return Ok(true);
            }
            Err(error) => writeln!(output, "\n{error}\n")?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_questions_end_in_a_token() {
        let dir = env::temp_dir().join(format!("ts-lead-{}", std::process::id()));
        let talk = |typed: &str| {
            let mut said = Vec::new();
            let made = talk(&dir, &mut typed.as_bytes(), &mut said).unwrap();
            (made, String::from_utf8(said).unwrap())
        };
        assert!(!talk("exit\r\n").0);
        assert!(!talk("lead\r\n").0);
        // No name: the question comes again.
        assert!(!talk("lead\n\n\n").0);
        let (made, said) = talk("что?\r\nLEAD\r\nАнна\r\nБелова\r\n\r\n");
        assert!(made && said.contains("-4"), "{said}");
        let team = std::fs::read_to_string(dir.join("members.json")).unwrap();
        assert!(team.contains("Анна Белова"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
