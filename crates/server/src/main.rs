// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The Tools Support server. Everything it knows lies in one folder:
//!
//! | file               | who writes it | what for                              |
//! |--------------------|---------------|---------------------------------------|
//! | `team.json`        | the server    | the team, with digests of the tokens  |
//! | `setup-code.txt`   | the server    | lets the first lead in (`lead.rs`)    |
//! | `new-lead`         | you           | an empty file: asks for such a code   |
//! | `base.txt`         | you           | base triggers for everyone            |
//! | `version.txt`      | you           | version of the app given out, `1.1.0` |
//! | `ToolsSupport.zip` | you           | the app itself, at `/download`        |
//!
//! It speaks plain HTTP and expects a proxy with a certificate in front of it.

mod shelf;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use shelf::Shelf;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::{env, io};
use ts_core::api::{FirstLead, FirstToken, Refusal, Request};
use ts_core::team::TeamError;

/// The longest request is a name with a role.
const MAX_BODY: usize = 8 * 1024;
/// A wrong token is answered this late. Guessing 122 bits is hopeless anyway; this
/// keeps a broken client from hammering.
const REFUSAL_DELAY: Duration = Duration::from_secs(1);

/// The token from `Authorization: Bearer …`.
fn token(headers: &HeaderMap) -> &str {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .unwrap_or_default()
}

async fn refuse(error: TeamError) -> Response {
    let status = match error {
        TeamError::Format | TeamError::Unknown | TeamError::Expired | TeamError::Code => {
            tokio::time::sleep(REFUSAL_DELAY).await;
            StatusCode::UNAUTHORIZED
        }
        TeamError::Forbidden | TeamError::HasLead => StatusCode::FORBIDDEN,
        TeamError::Name | TeamError::Full => StatusCode::UNPROCESSABLE_ENTITY,
    };
    (status, Json(Refusal { error })).into_response()
}

/// Details go to the log, not to whoever asked.
fn broken(what: &str, error: &io::Error) -> Response {
    eprintln!("{what}: {error}");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

async fn call(State(shelf): State<Arc<Shelf>>, headers: HeaderMap, Json(request): Json<Request>) -> Response {
    match shelf.answer(token(&headers), &request, Utc::now()) {
        Ok(Ok(answer)) => Json(answer).into_response(),
        Ok(Err(error)) => refuse(error).await,
        Err(error) => broken("team.json", &error),
    }
}

async fn first(State(shelf): State<Arc<Shelf>>, Json(lead): Json<FirstLead>) -> Response {
    match shelf.first_lead(&lead.code, &lead.name, Utc::now()) {
        Ok(Ok(token)) => Json(FirstToken { token }).into_response(),
        Ok(Err(error)) => refuse(error).await,
        Err(error) => broken("team.json", &error),
    }
}

async fn triggers(State(shelf): State<Arc<Shelf>>, headers: HeaderMap) -> Response {
    if let Err(error) = shelf.check(token(&headers), Utc::now()) {
        return refuse(error).await;
    }
    file(&shelf, "base.txt", "text/plain; charset=utf-8").await
}

/// Open to everyone: a browser that follows the link has no token.
// shortcut: the archive is read whole for every download, stream it once it outgrows
// some tens of megabytes.
async fn download(State(shelf): State<Arc<Shelf>>) -> Response {
    file(&shelf, "ToolsSupport.zip", "application/zip").await
}

async fn file(shelf: &Shelf, name: &'static str, kind: &'static str) -> Response {
    match tokio::fs::read(shelf.path(name)).await {
        Ok(bytes) => {
            let name = format!("attachment; filename=\"{name}\"");
            let headers = [
                (header::CONTENT_TYPE, kind.to_owned()),
                (header::CONTENT_DISPOSITION, name),
            ];
            (headers, bytes).into_response()
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => StatusCode::NOT_FOUND.into_response(),
        Err(error) => broken(name, &error),
    }
}

fn router(shelf: Shelf) -> Router {
    Router::new()
        .route("/api/v1/call", post(call))
        .route("/api/v1/first", post(first))
        .route("/api/v1/triggers", get(triggers))
        .route("/download", get(download))
        .route("/health", get(|| async { "ok" }))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(Arc::new(shelf))
}

/// Resolves when the system asks to stop. A container does not stop by itself: its
/// first process gets no default handler.
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => {
                tokio::select! {
                    _ = terminate.recv() => {}
                    _ = tokio::signal::ctrl_c() => {}
                }
                return;
            }
            Err(error) => eprintln!("signals: {error}"),
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let address = env::var("LISTEN").unwrap_or_else(|_| "127.0.0.1:8080".to_owned());
    let data = PathBuf::from(env::var("DATA").unwrap_or_else(|_| "data".to_owned()));
    let shelf = Shelf::open(data.clone())?;
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!(
        "Tools Support server {}: http://{address}, data in {}",
        env!("CARGO_PKG_VERSION"),
        data.display()
    );
    axum::serve(listener, router(shelf))
        .with_graceful_shutdown(stopped())
        .await
}
