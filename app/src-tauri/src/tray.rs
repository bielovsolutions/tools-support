// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The icon by the clock: the app lives there while its window is closed.

use crate::{change, mark, show_main};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use ts_core::i18n::tr;

/// Kept to give them new names when the language changes.
struct Items {
    open: MenuItem<Wry>,
    counter: MenuItem<Wry>,
    made: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

pub fn create(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", tr("Открыть Tools Support"), true, None::<&str>)?;
    let counter = MenuItem::with_id(app, "counter", tr("Оверлей счётчика"), true, None::<&str>)?;
    let made = MenuItem::with_id(app, mark::ID, mark::label(), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", tr("Выйти"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &counter, &made, &quit])?;
    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Tools Support")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "counter" => {
                let toggled = change(app, |store| {
                    let mut settings = store.settings.clone();
                    settings.counter.enabled = !settings.counter.enabled;
                    store.set_settings(settings)
                });
                if let Err(error) = toggled {
                    eprintln!("tray: {error}");
                }
            }
            mark::ID => mark::visit(),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(Items {
        open,
        counter,
        made,
        quit,
    });
    Ok(())
}

/// Names the menu in the current language.
pub fn relabel(app: &AppHandle) {
    let items = app.state::<Items>();
    let names = [
        (&items.open, tr("Открыть Tools Support").to_owned()),
        (&items.counter, tr("Оверлей счётчика").to_owned()),
        (&items.made, mark::label()),
        (&items.quit, tr("Выйти").to_owned()),
    ];
    for (item, name) in names {
        if let Err(error) = item.set_text(name) {
            eprintln!("tray: {error}");
        }
    }
}
