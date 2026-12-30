// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The team's server. Its address stands in `server.txt` next to the program; without
//! that file the app works on its own and the team lives on this computer.

use crate::store::{Error, Store};
use crate::{App, change};
use chrono::Utc;
use std::net::IpAddr;
use std::time::Duration;
use std::{env, fs, thread};
use tauri::{AppHandle, Emitter, Manager, Url};
use ts_core::api::{Answer, FirstLead, FirstToken, NOTICE_EVENT, Refusal, Request};
use ts_core::i18n::{tr, trf};
use ts_core::team::TeamError;
use ts_core::tickets::moscow;

/// How often the app reports and asks for news.
const PULSE: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(15);
/// Larger than any base file or team.
const MAX_ANSWER: u64 = 10 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(transparent)]
    Refused(#[from] TeamError),
    /// No usable answer: the network, the proxy or the server itself.
    #[error("{0}")]
    Offline(String),
    #[error(transparent)]
    Store(#[from] Error),
}

fn offline(reason: impl std::fmt::Display) -> Failure {
    eprintln!("server: {reason}");
    Failure::Offline(tr("Нет связи с сервером. Проверьте интернет и попробуйте ещё раз").to_owned())
}

/// The address from `server.txt`: the first line that is not empty or a comment.
pub fn read_address() -> Result<Option<String>, String> {
    let exe = env::current_exe().ok();
    let file = exe
        .as_deref()
        .and_then(|exe| exe.parent())
        .map(|dir| dir.join("server.txt"));
    let Some(text) = file.and_then(|file| fs::read_to_string(file).ok()) else {
        return Ok(None);
    };
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .map(check_address)
        .transpose()
}

/// The token goes with every request, so it needs a protected connection. Only this
/// computer and the own network may do without. Returns `https://host:port`.
fn check_address(text: &str) -> Result<String, String> {
    let wrong = || trf!("Неверный адрес в server.txt: {}", text);
    let url = Url::parse(text).map_err(|_| wrong())?;
    let host = url.host_str().ok_or_else(wrong)?;
    if url.path() != "/" || url.query().is_some() || !url.username().is_empty() {
        return Err(wrong());
    }
    let near = match host.trim_matches(['[', ']']).parse() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local(),
        Err(_) => host == "localhost",
    };
    match url.scheme() {
        "https" => {}
        "http" if near => {}
        "http" => return Err(tr("Адрес в server.txt должен начинаться с https://").to_owned()),
        _ => return Err(wrong()),
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

pub struct Server {
    address: String,
    agent: ureq::Agent,
}

impl Server {
    pub fn new(address: String) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            // Another address must never receive the token.
            .max_redirects(0)
            .http_status_as_error(false);
        #[cfg(windows)]
        let config = config.tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        );
        Self {
            address,
            agent: config.build().into(),
        }
    }

    pub fn download_link(&self) -> String {
        format!("{}/download", self.address)
    }

    fn call(&self, token: &str, request: &Request) -> Result<Answer, Failure> {
        let response = self
            .agent
            .post(format!("{}/api/v1/call", self.address))
            .header("Authorization", format!("Bearer {token}"))
            .send_json(request)
            .map_err(offline)?;
        serde_json::from_slice(&body(response)?).map_err(offline)
    }

    /// The token of the first lead, for the code of whoever set up the server.
    pub fn first_lead(&self, code: &str, name: &str) -> Result<String, Failure> {
        let response = self
            .agent
            .post(format!("{}/api/v1/first", self.address))
            .send_json(FirstLead {
                code: code.to_owned(),
                name: name.to_owned(),
            })
            .map_err(offline)?;
        let first: FirstToken = serde_json::from_slice(&body(response)?).map_err(offline)?;
        Ok(first.token)
    }

    fn triggers(&self, token: &str) -> Result<Vec<u8>, Failure> {
        let response = self
            .agent
            .get(format!("{}/api/v1/triggers", self.address))
            .header("Authorization", format!("Bearer {token}"))
            .call()
            .map_err(offline)?;
        body(response)
    }
}

/// The body of an answer, or the refusal in it.
fn body(mut response: ureq::http::Response<ureq::Body>) -> Result<Vec<u8>, Failure> {
    let bytes = response
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_to_vec()
        .map_err(offline)?;
    if response.status().is_success() {
        return Ok(bytes);
    }
    // A proxy in between answers in its own words.
    match serde_json::from_slice::<Refusal>(&bytes) {
        Ok(refusal) => Err(refusal.error.into()),
        Err(_) => Err(offline(response.status())),
    }
}

/// Asks the server, or the team on this computer when there is none. Blocking.
fn ask(app: &AppHandle, token: &str, request: &Request) -> Result<Answer, Failure> {
    let state = app.state::<App>();
    match &state.server {
        Some(server) => server.call(token, request),
        None => Ok(state.store().local_answer(token, request, Utc::now())?),
    }
}

fn hello(app: &AppHandle) -> Request {
    let now = Utc::now();
    let tickets = app
        .state::<App>()
        .store()
        .ledger
        .day(moscow(now).date_naive())
        .count;
    Request::Hello { tickets }
}

pub fn sign_in(app: &AppHandle, token: &str) -> Result<(), String> {
    let answer = ask(app, token, &hello(app)).map_err(|e| e.to_string())?;
    change(app, |store| store.sign_in(token, answer, Utc::now()))?;
    load_first_triggers(app);
    Ok(())
}

/// Something about the team, in the name of whoever is signed in. Returns the token
/// when one was made.
pub fn request(app: &AppHandle, request: &Request) -> Result<Option<String>, String> {
    let token = app.state::<App>().store().token();
    let token = token.ok_or_else(|| TeamError::Forbidden.to_string())?;
    let mut answer = ask(app, &token, request).map_err(|e| e.to_string())?;
    let given = answer.token.take();
    change(app, |store| store.refresh(&token, answer, Utc::now()))?;
    Ok(given)
}

/// Loads the base triggers of the server.
pub fn update_base(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<App>();
    let (token, version) = {
        let store = state.store();
        (store.token(), store.server_triggers())
    };
    let (Some(server), Some(token), Some(version)) = (&state.server, token, version) else {
        return Err(tr("На сервере нет базовых триггеров").to_owned());
    };
    let text = server.triggers(&token).map_err(|e| e.to_string())?;
    change(app, |store| store.set_base(text, Some(version), Utc::now()))
}

/// Someone new starts with the triggers of the team. Later sets wait for the button:
/// they replace the edits made here.
fn load_first_triggers(app: &AppHandle) {
    let wanted = {
        let state = app.state::<App>();
        let store = state.store();
        !store.has_base() && store.server_triggers().is_some()
    };
    if wanted && let Err(error) = update_base(app) {
        eprintln!("base triggers: {error}");
    }
}

/// Reports to the server every minute, so the team sees who is there, and notices a
/// token that was taken away.
pub fn start(app: AppHandle) {
    thread::spawn(move || {
        loop {
            pulse(&app);
            if app.state::<App>().server.is_none() {
                return;
            }
            thread::sleep(PULSE);
        }
    });
}

fn pulse(app: &AppHandle) {
    let Some(token) = app.state::<App>().store().token() else {
        return;
    };
    let failed = match ask(app, &token, &hello(app)) {
        Ok(answer) => change(app, |store| store.refresh(&token, answer, Utc::now())),
        Err(Failure::Refused(error)) | Err(Failure::Store(Error::Team(error))) => {
            // Meanwhile the user may have signed in with another one.
            let current = app.state::<App>().store().token();
            if current.as_ref() != Some(&token) {
                return;
            }
            let done = change(app, Store::sign_out);
            if let Err(error) = app.emit(NOTICE_EVENT, error.to_string()) {
                eprintln!("notice: {error}");
            }
            done
        }
        Err(_) => change(app, |store| {
            store.went_offline();
            Ok(())
        }),
    };
    if let Err(error) = failed {
        eprintln!("session: {error}");
    }
    load_first_triggers(app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn only_protected_or_near_addresses_are_taken() {
        for (text, address) in [
            ("https://tools.example.com", "https://tools.example.com"),
            (
                "https://tools.example.com:8443/",
                "https://tools.example.com:8443",
            ),
            ("http://localhost:8080", "http://localhost:8080"),
            ("http://127.0.0.1:8080/", "http://127.0.0.1:8080"),
            ("http://192.168.1.5:8080", "http://192.168.1.5:8080"),
            ("http://[::1]:8080", "http://[::1]:8080"),
        ] {
            assert_eq!(check_address(text).as_deref(), Ok(address));
        }
        for text in [
            "tools.example.com",
            "http://tools.example.com",
            "http://localhost.example.com",
            "http://8.8.8.8",
            "ftp://127.0.0.1",
            "https://me:secret@example.com",
            "https://example.com/path",
            "",
        ] {
            assert!(check_address(text).is_err(), "{text}");
        }
    }

    /// Answers one request with the given text and returns what was asked.
    fn serve_once(answer: &'static str) -> (Server, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let served = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = String::new();
            let mut buffer = [0; 4096];
            while !asked.ends_with('}') {
                let n = stream.read(&mut buffer).unwrap();
                asked.push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
            stream.write_all(answer.as_bytes()).unwrap();
            asked
        });
        (Server::new(address), served)
    }

    #[test]
    fn refusals_and_strange_answers_are_told_apart() {
        let hello = Request::Hello { tickets: 3 };
        let (server, served) = serve_once(
            "HTTP/1.1 401 Unauthorized\r\ncontent-length: 19\r\nconnection: close\r\n\r\n{\"error\":\"Unknown\"}",
        );
        assert!(matches!(
            server.call("secret", &hello),
            Err(Failure::Refused(TeamError::Unknown))
        ));
        assert!(served.join().unwrap().contains("Bearer secret"));

        // A redirect is not followed: the token would go along.
        for strange in [
            "HTTP/1.1 302 Found\r\nlocation: http://127.0.0.1:1/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            "HTTP/1.1 502 Bad Gateway\r\ncontent-length: 5\r\nconnection: close\r\n\r\noops!",
            "HTTP/1.1 200 OK\r\ncontent-length: 5\r\nconnection: close\r\n\r\noops!",
        ] {
            let (server, served) = serve_once(strange);
            assert!(matches!(server.call("secret", &hello), Err(Failure::Offline(_))));
            served.join().unwrap();
        }
    }
}
