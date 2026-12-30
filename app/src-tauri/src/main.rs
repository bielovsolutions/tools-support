// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

// No console window behind the release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod fit;
mod guard;
mod input;
mod lead;
mod mark;
mod net;
mod overlays;
mod store;
mod tray;

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use ts_core::api::{STATE_EVENT, State};
use ts_core::i18n::{self, trf};

pub const MAIN_WINDOW: &str = "main";

pub struct App {
    store: Mutex<store::Store>,
    /// The backup file chosen for import, until it is applied.
    pending_backup: Mutex<Option<PathBuf>>,
    /// `None` when the app works on its own.
    pub server: Option<net::Server>,
}

impl App {
    pub fn store(&self) -> MutexGuard<'_, store::Store> {
        // A panic in another thread leaves the data itself intact.
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn pending_backup(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.pending_backup.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn snapshot(app: &AppHandle) -> State {
    let version = app.package_info().version.to_string();
    app.state::<App>().store().state(&version, input::is_elevated())
}

/// Every change goes through here, so all windows stay in step with the data.
pub fn change<T>(
    app: &AppHandle,
    action: impl FnOnce(&mut store::Store) -> Result<T, store::Error>,
) -> Result<T, String> {
    let language = i18n::current();
    let result = action(&mut app.state::<App>().store());
    if i18n::current() != language {
        tray::relabel(app);
    }
    let state = snapshot(app);
    if let Err(error) = app.emit(STATE_EVENT, &state) {
        eprintln!("state event: {error}");
    }
    overlays::sync(app, &state);
    result.map_err(|e| e.to_string())
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        // The screen may be another one by now.
        fit::apply(&window);
        // Each step is best effort: a failure leaves the window as it was.
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn main() {
    // Before anything can load a library.
    #[cfg(windows)]
    {
        ts_platform::process::restrict_dll_search();
        ts_platform::process::wait_for_previous();
    }
    if lead::asked_for() {
        #[cfg(windows)]
        ts_platform::process::use_console();
        std::process::exit(lead::run());
    }
    let result = tauri::Builder::default()
        // Must be the first plugin: a second start only brings the window back.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_main(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(guard::navigation())
        // Without this the window library registers for raw input, and Windows
        // then skips our keyboard hook while one of our windows has the focus:
        // hotkeys and key releases get lost.
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .setup(|app| {
            let dir = app.path().data_dir()?.join("ToolsSupport");
            // A wrong address stops the start: going on without the server would let
            // anyone set up a team of their own.
            let server = net::read_address()?;
            let store = store::Store::open(dir, server.clone())?;
            let live = store.live.clone();
            app.manage(App {
                store: Mutex::new(store),
                pending_backup: Mutex::default(),
                server: server.map(net::Server::new),
            });
            tray::create(app)?;
            if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
                fit::apply(&window);
            }
            overlays::start(app.handle());
            input::start(app.handle().clone(), live);
            net::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window keeps triggers and the counter working.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == MAIN_WINDOW
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::load,
            commands::save_settings,
            commands::add_tickets,
            commands::sign_in,
            commands::sign_out,
            commands::team,
            commands::update_base,
            commands::download_app,
            commands::reset_day,
            commands::set_day,
            commands::set_norms,
            commands::save_overlays,
            commands::pick_overlay_image,
            commands::overlay_image,
            commands::resize_overlay,
            commands::set_move_mode,
            commands::close_menu,
            commands::menu_active,
            commands::insert_trigger,
            commands::list_triggers,
            commands::edit_trigger,
            commands::delete_triggers,
            commands::set_recording,
            commands::import_base,
            commands::reload_triggers,
            commands::find_duplicates,
            commands::resolve_duplicates,
            commands::load_rules,
            commands::save_rules,
            commands::import_rules,
            commands::export_backup,
            commands::pick_backup,
            commands::import_backup,
            commands::reset_settings,
            commands::cache_size,
            commands::clear_cache,
            commands::open_folder,
            commands::restart_elevated,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        let text = trf!("Приложение не запустилось: {}", error);
        eprintln!("{text}");
        #[cfg(windows)]
        ts_platform::process::alert(&text);
        std::process::exit(1);
    }
}
