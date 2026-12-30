// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The folder with the data, and the team kept in memory.

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;
use std::{fs, io};
use ts_core::api::{Answer, Request};
use ts_core::storage;
use ts_core::team::{Role, Team, TeamError, token_from};

const CODE_FILE: &str = "setup-code.txt";

/// What `base.txt` was when its digest was counted.
#[derive(Default)]
struct Counted {
    stamp: Option<(SystemTime, u64)>,
    digest: String,
}

pub struct Shelf {
    dir: PathBuf,
    team: Mutex<Team>,
    triggers: Mutex<Counted>,
}

/// # Panics
/// Without random bytes from the system nothing here would be safe.
fn fresh() -> String {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).expect("random bytes from the system");
    token_from(bytes)
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic elsewhere leaves the data itself intact.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// Reads the team. Makes a code for the first lead when there is none, or when
    /// asked to by the file `new-lead`. A damaged `team.json` stops the start:
    /// beginning with an empty team would shut everyone out.
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let team: Team = storage::load(&dir.join("team.json")).map_err(io::Error::other)?;
        let (asked, code) = (dir.join("new-lead"), dir.join(CODE_FILE));
        if asked.exists() || !team.has_lead() && !code.exists() {
            storage::write_atomic(&code, format!("{}\n", fresh()).as_bytes())?;
            if asked.exists() {
                fs::remove_file(asked)?;
            }
        }
        if code.exists() {
            println!("The code for the first lead is in {}", code.display());
        }
        Ok(Self {
            dir,
            team: Mutex::new(team),
            triggers: Mutex::default(),
        })
    }

    /// The token of a lead for whoever has the code. The code lasts until a new lead
    /// signs in, so a token lost on the way can be made again.
    pub fn first_lead(
        &self,
        code: &str,
        name: &str,
        now: DateTime<Utc>,
    ) -> io::Result<Result<String, TeamError>> {
        let mut team = locked(&self.team);
        let real = match fs::read_to_string(self.path(CODE_FILE)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Err(TeamError::HasLead)),
            Err(error) => return Err(error),
        };
        if !Team::code_fits(code, &real) {
            return Ok(Err(TeamError::Code));
        }
        let mut next = team.clone();
        let token = match next.add_lead(name, now, &fresh) {
            Ok(token) => token,
            Err(error) => return Ok(Err(error)),
        };
        storage::save(&self.path("team.json"), &next).map_err(io::Error::other)?;
        *team = next;
        println!(
            "{} a token for the lead {name:?} was made with the code",
            now.format("%F %T")
        );
        Ok(Ok(token))
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    pub fn check(&self, token: &str, now: DateTime<Utc>) -> Result<(), TeamError> {
        locked(&self.team).check(token, now)
    }

    /// The outer error is the disk, the inner one a refusal.
    pub fn answer(
        &self,
        token: &str,
        request: &Request,
        now: DateTime<Utc>,
    ) -> io::Result<Result<Answer, TeamError>> {
        let mut answer = {
            let mut team = locked(&self.team);
            // Changed on a copy: memory follows the file only after it was written.
            let mut next = team.clone();
            let (answer, save) = match next.answer(token, request, now, &fresh) {
                Ok(done) => done,
                Err(error) => return Ok(Err(error)),
            };
            if save {
                storage::save(&self.path("team.json"), &next).map_err(io::Error::other)?;
                if matches!(request, Request::Hello { .. }) && answer.account.role == Role::Lead {
                    self.forget_code();
                }
                let what = match request {
                    Request::Hello { .. } => "signed in for the first time".to_owned(),
                    Request::Rename { name } => format!("is now called {name:?}"),
                    Request::Create { name, role, .. } => format!("made a token for {name:?}, {role:?}"),
                    Request::Renew { id } => format!("replaced the token of {id}"),
                    Request::Edit { id, name, role, .. } => format!("changed {id}: {name:?}, {role:?}"),
                    Request::Remove { id } => format!("removed {id}"),
                };
                println!("{} {:?} {what}", now.format("%F %T"), answer.account.name);
            }
            *team = next;
            answer
        };
        answer.triggers = self.triggers();
        answer.release = self.release();
        Ok(Ok(answer))
    }

    /// Somebody can give out tokens now, so the code is only a danger.
    fn forget_code(&self) {
        let file = self.path(CODE_FILE);
        if file.exists()
            && let Err(error) = fs::remove_file(&file)
        {
            eprintln!("{}: {error}", file.display());
        }
    }

    /// Tells one `base.txt` from another. Read again only when the file changed.
    fn triggers(&self) -> Option<String> {
        let file = self.path("base.txt");
        let data = fs::metadata(&file).ok()?;
        let stamp = Some((data.modified().ok()?, data.len()));
        let mut counted = locked(&self.triggers);
        if counted.stamp != stamp {
            let digest = Sha256::digest(fs::read(&file).ok()?);
            counted.digest = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
            counted.stamp = stamp;
        }
        Some(counted.digest.clone())
    }

    fn release(&self) -> Option<String> {
        let text = fs::read_to_string(self.path("version.txt")).ok()?;
        let version = text.trim().trim_start_matches('v');
        let fine = !version.is_empty() && version.len() <= 20;
        (fine && self.path("ToolsSupport.zip").exists()).then(|| version.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_core::team::Role;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ts-server-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn code(shelf: &Shelf) -> String {
        fs::read_to_string(shelf.path(CODE_FILE)).unwrap()
    }

    #[test]
    fn the_first_lead_gets_in_and_the_team_survives_a_restart() {
        let dir = temp("first");
        let now = Utc::now();
        let hello = Request::Hello { tickets: 0 };
        let first = code(&Shelf::open(dir.clone()).unwrap());
        // A restart keeps the code that was already passed on.
        let shelf = Shelf::open(dir.clone()).unwrap();
        assert_eq!(code(&shelf), first);
        assert_eq!(
            shelf.first_lead(&fresh(), "Анна", now).unwrap(),
            Err(TeamError::Code)
        );
        assert_eq!(shelf.first_lead(&first, " ", now).unwrap(), Err(TeamError::Name));
        let lost = shelf.first_lead(&first, "Анна", now).unwrap().unwrap();
        let lead = shelf.first_lead(&first, "Анна", now).unwrap().unwrap();
        assert!(shelf.check(&lost, now).is_err());
        shelf.answer(&lead, &hello, now).unwrap().unwrap();
        assert_eq!(
            shelf.first_lead(&first, "Чужой", now).unwrap(),
            Err(TeamError::HasLead)
        );

        let create = Request::Create {
            name: "Вера".into(),
            role: Role::Lead,
            group: 0,
        };
        let token = shelf.answer(&lead, &create, now).unwrap().unwrap().token.unwrap();
        let shelf = Shelf::open(dir.clone()).unwrap();
        assert!(!shelf.path(CODE_FILE).exists());
        let answer = shelf.answer(&token, &hello, now).unwrap().unwrap();
        assert_eq!(
            (answer.account.name.as_str(), answer.account.role),
            ("Вера", Role::Lead)
        );

        // The way back in for whoever runs the server.
        fs::write(dir.join("new-lead"), "").unwrap();
        let shelf = Shelf::open(dir.clone()).unwrap();
        assert!(!dir.join("new-lead").exists());
        let back = shelf.first_lead(&code(&shelf), "Олег", now).unwrap().unwrap();
        assert!(shelf.answer(&back, &hello, now).unwrap().is_ok());
        assert!(shelf.check(&lead, now).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_damaged_team_stops_the_start() {
        let dir = temp("damaged");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("team.json"), "{").unwrap();
        assert!(Shelf::open(dir.clone()).is_err());
        assert_eq!(fs::read_to_string(dir.join("team.json")).unwrap(), "{");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn new_triggers_and_releases_are_noticed() {
        let dir = temp("files");
        let shelf = Shelf::open(dir.clone()).unwrap();
        assert_eq!((shelf.triggers(), shelf.release()), (None, None));
        fs::write(dir.join("base.txt"), ":?:a::one\n").unwrap();
        let one = shelf.triggers().unwrap();
        fs::write(dir.join("base.txt"), ":?:a::another\n").unwrap();
        assert_ne!(shelf.triggers().unwrap(), one);
        // Nothing to give out without the file itself.
        fs::write(dir.join("version.txt"), "v1.1.0\r\n").unwrap();
        assert_eq!(shelf.release(), None);
        fs::write(dir.join("ToolsSupport.zip"), "zip").unwrap();
        assert_eq!(shelf.release().as_deref(), Some("1.1.0"));
        fs::remove_dir_all(dir).unwrap();
    }
}
