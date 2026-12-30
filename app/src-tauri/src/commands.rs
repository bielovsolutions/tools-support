// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Calls from the interface. All are `async`, so they never block the window
//! thread (creating a window from a synchronous command deadlocks on Windows).

use crate::store::{Error, Store, files};
use crate::{change, input, net, overlays, snapshot};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use chrono::{NaiveDate, Utc};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use ts_core::api::{Request, State};
use ts_core::backup::{Info, Parts};
use ts_core::i18n::tr;
use ts_core::overlay::Overlay;
use ts_core::rules::RuleBook;
use ts_core::settings::Settings;
use ts_core::team::clean_token;
use ts_core::tickets::Norms;
use ts_core::trigger::{Duplicate, Trigger};

type Result<T = ()> = std::result::Result<T, String>;

/// Lets the user choose a file; `None` when the dialog was cancelled.
fn pick_file(app: &AppHandle, name: &str, extensions: &[&str]) -> Option<PathBuf> {
    app.dialog()
        .file()
        .add_filter(name, extensions)
        .blocking_pick_file()
        .and_then(|path| path.into_path().ok())
}

#[tauri::command]
pub async fn load(app: AppHandle) -> State {
    snapshot(&app)
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> Result {
    change(&app, |store| store.set_settings(settings))
}

/// Runs work that waits for the network without holding up other commands.
async fn waiting<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle) -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || work(&app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn sign_in(app: AppHandle, token: String) -> Result {
    let token = clean_token(&token).map_err(|e| e.to_string())?;
    waiting(app, move |app| net::sign_in(app, &token)).await
}

#[tauri::command]
pub async fn sign_out(app: AppHandle) -> Result {
    change(&app, Store::sign_out)
}

/// Everything about the team. Returns the token when one was made.
#[tauri::command]
pub async fn team(app: AppHandle, request: Request) -> Result<Option<String>> {
    waiting(app, move |app| net::request(app, &request)).await
}

/// Base triggers from the server.
#[tauri::command]
pub async fn update_base(app: AppHandle) -> Result {
    waiting(app, net::update_base).await
}

/// Opens the page of the server that gives out the app.
#[tauri::command]
pub async fn download_app(app: AppHandle) -> Result {
    let state = app.state::<crate::App>();
    let server = state.server.as_ref().ok_or(tr("Сервер не настроен"))?;
    std::process::Command::new(system_program(false))
        .arg(server.download_link())
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_tickets(app: AppHandle, delta: i32) -> Result {
    change(&app, |store| store.add_tickets(Utc::now(), delta))
}

#[tauri::command]
pub async fn reset_day(app: AppHandle) -> Result {
    change(&app, |store| store.reset_day(Utc::now()))
}

#[tauri::command]
pub async fn set_day(app: AppHandle, date: NaiveDate, count: u32) -> Result {
    change(&app, |store| store.set_day(Utc::now(), date, count))
}

#[tauri::command]
pub async fn set_norms(app: AppHandle, norms: Norms) -> Result {
    change(&app, |store| store.set_norms(Utc::now(), norms))
}

#[tauri::command]
pub async fn save_overlays(app: AppHandle, overlays: Vec<Overlay>) -> Result {
    change(&app, |store| store.set_overlays(overlays))
}

#[tauri::command]
pub async fn pick_overlay_image(app: AppHandle) -> Result<Option<String>> {
    let Some(path) = pick_file(&app, tr("Картинка"), &["png", "jpg", "jpeg"]) else {
        return Ok(None);
    };
    change(&app, |store| store.add_overlay_image(&path).map(Some))
}

/// The picture as a `data:` URL, so windows need no file system access.
#[tauri::command]
pub async fn overlay_image(app: AppHandle, file: String) -> Result<String> {
    let bytes = app
        .state::<crate::App>()
        .store()
        .overlay_picture(&file)
        .map_err(|e| e.to_string())?;
    let kind = if file.to_lowercase().ends_with(".png") {
        "png"
    } else {
        "jpeg"
    };
    Ok(format!("data:image/{kind};base64,{}", STANDARD.encode(bytes)))
}

/// An overlay page reports the size of what it drew; the window follows it.
#[tauri::command]
pub async fn resize_overlay(window: WebviewWindow, width: f64, height: f64) -> Result {
    overlays::resize(&window, width, height).map_err(|e| e.to_string())
}

/// `save` keeps the dragged positions; otherwise the overlays jump back.
#[tauri::command]
pub async fn set_move_mode(app: AppHandle, on: bool, save: bool) -> Result {
    overlays::set_move_mode(&app, on, save)
}

/// Asked by the menu page when it loads: it may have missed the opening event.
#[tauri::command]
pub async fn menu_active() -> bool {
    overlays::menu_is_active()
}

#[tauri::command]
pub async fn close_menu(app: AppHandle) {
    overlays::close_menu(&app);
}

/// Types a trigger into the focused window. The page names the word, never the text, so
/// it can't make the app type anything that is not in the user's files.
#[tauri::command]
pub async fn insert_trigger(app: AppHandle, word: String, custom: bool) -> Result {
    let response = {
        let state = app.state::<crate::App>();
        let store = state.store();
        let (base, own) = store.triggers();
        let set = if custom { own } else { base };
        // Later lines win, as in the engine.
        set.iter()
            .rev()
            .find(|t| t.word == word)
            .map(|t| t.response.clone())
    };
    let response = response.ok_or(tr("Триггер не найден: перезагрузите триггеры"))?;
    overlays::close_menu(&app);
    input::insert(response);
    Ok(())
}

#[tauri::command]
pub async fn list_triggers(app: AppHandle) -> (Vec<Trigger>, Vec<Trigger>) {
    let state = app.state::<crate::App>();
    let store = state.store();
    let (base, custom) = store.triggers();
    (base.to_vec(), custom.to_vec())
}

#[tauri::command]
pub async fn edit_trigger(
    app: AppHandle,
    custom: bool,
    old: Option<String>,
    trigger: Option<Trigger>,
) -> Result {
    change(&app, |store| store.edit_trigger(custom, old.as_deref(), trigger))
}

#[tauri::command]
pub async fn delete_triggers(app: AppHandle, items: Vec<(bool, String)>) -> Result {
    change(&app, |store| store.delete_triggers(&items))
}

/// While `true`, bound keys reach the page instead of acting.
#[tauri::command]
pub async fn set_recording(on: bool) {
    input::set_recording(on);
}

#[tauri::command]
pub async fn import_base(app: AppHandle) -> Result<bool> {
    let Some(path) = pick_file(&app, tr("Триггеры"), &["txt", "ahk"]) else {
        return Ok(false);
    };
    change(&app, |store| store.import_base(&path, Utc::now()).map(|()| true))
}

#[tauri::command]
pub async fn reload_triggers(app: AppHandle) -> Result {
    change(&app, Store::reload_triggers)
}

#[tauri::command]
pub async fn find_duplicates(app: AppHandle) -> Vec<Duplicate> {
    app.state::<crate::App>().store().duplicates()
}

#[tauri::command]
pub async fn resolve_duplicates(app: AppHandle, keep_base: Vec<String>, keep_custom: Vec<String>) -> Result {
    change(&app, |store| store.resolve_duplicates(&keep_base, &keep_custom))
}

#[tauri::command]
pub async fn load_rules(app: AppHandle) -> RuleBook {
    app.state::<crate::App>().store().rules.clone()
}

#[tauri::command]
pub async fn save_rules(app: AppHandle, rules: RuleBook) -> Result {
    change(&app, |store| store.set_rules(rules, Utc::now()))
}

#[tauri::command]
pub async fn import_rules(app: AppHandle) -> Result<bool> {
    let Some(path) = pick_file(&app, tr("Правила"), &["json"]) else {
        return Ok(false);
    };
    change(&app, |store| store.import_rules(&path, Utc::now()).map(|()| true))
}

#[tauri::command]
pub async fn export_backup(app: AppHandle, parts: Parts) -> Result<bool> {
    let file = app
        .dialog()
        .file()
        .add_filter(tr("Резервная копия"), &["json"])
        .set_file_name("tools-support-backup.json")
        .blocking_save_file()
        .and_then(|path| path.into_path().ok());
    let Some(path) = file else { return Ok(false) };
    let exported: std::result::Result<(), Error> = app.state::<crate::App>().store().export(&path, parts);
    exported.map(|()| true).map_err(|e| e.to_string())
}

/// Lets the user choose a backup and tells what is in it. The path stays on this
/// side, so the page can never name a file to read.
#[tauri::command]
pub async fn pick_backup(app: AppHandle) -> Result<Option<Info>> {
    let Some(path) = pick_file(&app, tr("Резервная копия"), &["json"]) else {
        return Ok(None);
    };
    let info = Store::inspect_backup(&path).map_err(|e| e.to_string())?;
    *app.state::<crate::App>().pending_backup() = Some(path);
    Ok(Some(info))
}

#[tauri::command]
pub async fn import_backup(app: AppHandle, parts: Parts) -> Result {
    let path = app.state::<crate::App>().pending_backup().take();
    let path = path.ok_or(tr("Сначала выберите файл"))?;
    change(&app, |store| store.import(&path, parts, Utc::now()))
}

#[tauri::command]
pub async fn reset_settings(app: AppHandle) -> Result {
    change(&app, Store::reset_settings)
}

/// What the browser engine keeps in its cache folders, in bytes.
#[tauri::command]
pub async fn cache_size(app: AppHandle) -> Result<u64> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    Ok(files::cache_size(&dir.join("EBWebView")))
}

#[tauri::command]
pub async fn clear_cache(window: WebviewWindow) -> Result {
    window.clear_all_browsing_data().map_err(|e| e.to_string())
}

/// Notepad for text files (`.txt` may be associated with anything), Explorer
/// for folders. Full paths: a bare name would also be searched next to our own
/// .exe, for example in the Downloads folder.
pub(crate) fn system_program(text_file: bool) -> PathBuf {
    if !cfg!(windows) {
        return "xdg-open".into();
    }
    let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    if text_file {
        windows.join("System32\\notepad.exe")
    } else {
        windows.join("explorer.exe")
    }
}

/// Opens one of the app's own folders or trigger files. The interface names it,
/// never a path, so a compromised page cannot launch anything else.
#[tauri::command]
pub async fn open_folder(app: AppHandle, folder: String) -> Result {
    let (dir, base, custom) = {
        let state = app.state::<crate::App>();
        let store = state.store();
        (store.dir().to_path_buf(), store.base_path(), store.custom_path())
    };
    let (path, file) = match folder.as_str() {
        "data" => (dir, false),
        "triggers" => (dir.join("triggers"), false),
        "base" => (base, true),
        "custom" => (custom, true),
        _ => return Err(tr("Неизвестная папка").into()),
    };
    // A file the user has not created yet starts empty.
    if file && !path.exists() {
        std::fs::write(&path, "").map_err(|e| e.to_string())?;
    }
    std::process::Command::new(system_program(file))
        .arg(path)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn restart_elevated(app: AppHandle) -> Result {
    // The new copy waits for this one to go. If the user says "No" nothing changed.
    input::restart_elevated().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}
