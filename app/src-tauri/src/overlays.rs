// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Windows drawn over other programs: counter, the user's overlays and the quick menu.

use crate::{App, change, input, snapshot};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use ts_core::api::{MENU_EVENT, MOVE_MODE_EVENT, OVERLAY_EVENT, State};
use ts_core::i18n::tr;
use ts_core::overlay::{Area, Background, Content, Position, arrange};

const COUNTER: &str = "counter";
const OVERLAY_PREFIX: &str = "overlay-";
const MENU: &str = "menu";
/// Distance from the screen edge and between stacked overlays, in logical pixels.
const MARGIN: f64 = 24.0;
const GAP: f64 = 12.0;
/// The size of a window whose page has not reported one yet.
const FIRST_SIZE: (f64, f64) = (240.0, 100.0);
/// Longer than the menu's fade in motion.css.
const MENU_FADE: Duration = Duration::from_millis(240);

/// Longer than the fade of an overlay in motion.css.
const OVERLAY_FADE: Duration = Duration::from_millis(380);

static MOVING: AtomicBool = AtomicBool::new(false);
/// The menu takes input. Its window may also exist only to show pinned panes.
static MENU_ACTIVE: AtomicBool = AtomicBool::new(false);
/// The window the menu was opened over.
static BEFORE_MENU: AtomicIsize = AtomicIsize::new(0);
/// The window to return to when the move mode ends.
static BEFORE_MOVE: AtomicIsize = AtomicIsize::new(0);
/// Serializes window creation and placing. The main thread must never take it:
/// its holder waits for the main thread.
static SYNC: Mutex<()> = Mutex::new(());
/// Logical sizes the pages reported, by window label. Kept while a window is
/// closed, so it comes back exactly where it was.
static SIZES: Mutex<BTreeMap<String, (f64, f64)>> = Mutex::new(BTreeMap::new());
/// Where the overlays were when the move mode began.
static MOVE_FROM: Mutex<Vec<(String, PhysicalPosition<i32>)>> = Mutex::new(Vec::new());
/// Overlays that have finished arriving. Only these are blurred: the blur is a
/// plain rectangle of the system and would show up ahead of the fade.
static SETTLED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
/// Longer than the entrance of an overlay in motion.css.
const ENTRANCE: Duration = Duration::from_millis(650);
/// Corner radius of the plate in an overlay window, as in hud.css.
#[cfg_attr(not(windows), allow(dead_code))]
const RADIUS: f64 = 8.0;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn in_move_mode() -> bool {
    MOVING.load(Ordering::SeqCst)
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn menu_is_open(app: &AppHandle) -> bool {
    MENU_ACTIVE.load(Ordering::SeqCst) && app.get_webview_window(MENU).is_some()
}

/// Creates the windows of the enabled overlays, and the hidden menu.
pub fn start(app: &AppHandle) {
    sync(app, &snapshot(app));
    let app = app.clone();
    thread::spawn(move || {
        let _guard = lock(&SYNC);
        // Loaded ahead, so the hotkey shows it at once.
        if app.get_webview_window(MENU).is_none() {
            report(create_menu(&app).map(drop));
        }
    });
}

fn label(id: u32) -> String {
    format!("{OVERLAY_PREFIX}{id}")
}

fn wanted(state: &State) -> Vec<String> {
    let mut wanted: Vec<String> = state
        .overlays
        .iter()
        .filter(|o| o.enabled)
        .map(|o| label(o.id))
        .collect();
    if state.settings.counter.enabled {
        wanted.push(COUNTER.to_owned());
    }
    wanted
}

/// Opens, closes and places overlay windows to match the data.
pub fn sync(app: &AppHandle, state: &State) {
    let wanted = wanted(state);
    let app = app.clone();
    // Never on the caller's thread: building a window inside an event handler
    // deadlocks on Windows.
    thread::spawn(move || {
        let guard = lock(&SYNC);
        // Every overlay page hears this and fades out or back in.
        report(app.emit(OVERLAY_EVENT, &wanted));
        let closing: Vec<WebviewWindow> = app
            .webview_windows()
            .into_iter()
            .filter(|(name, _)| name == COUNTER || name.starts_with(OVERLAY_PREFIX))
            .filter(|(name, _)| !wanted.contains(name))
            .map(|(_, window)| window)
            .collect();
        for name in &wanted {
            if app.get_webview_window(name).is_none() {
                report(create(&app, name));
            }
        }
        // A window on its way out loses the blur before it starts to fade.
        lock(&SETTLED).retain(|name| wanted.contains(name));
        let arriving: Vec<String> = {
            let settled = lock(&SETTLED);
            wanted
                .iter()
                .filter(|name| !settled.contains(*name))
                .cloned()
                .collect()
        };
        place_all(&app);
        apply_blur(&app);
        drop(guard);
        if !arriving.is_empty() {
            settle(&app, arriving);
        }
        if closing.is_empty() {
            return;
        }
        thread::sleep(OVERLAY_FADE);
        let _guard = lock(&SYNC);
        // Some may have been switched on again meanwhile.
        let still = self::wanted(&snapshot(&app));
        for window in closing {
            if !still.iter().any(|name| name == window.label()) {
                report(window.destroy());
            }
        }
    });
}

/// Lets new windows be blurred once their entrance is over.
fn settle(app: &AppHandle, names: Vec<String>) {
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(ENTRANCE);
        let _guard = lock(&SYNC);
        let still = wanted(&snapshot(&app));
        lock(&SETTLED).extend(names.into_iter().filter(|name| still.contains(name)));
        apply_blur(&app);
    });
}

/// Whether there is a see-through plate under this window to blur behind.
#[cfg_attr(not(windows), allow(dead_code))]
fn has_glass(state: &State, name: &str) -> bool {
    if name == COUNTER {
        return state.settings.counter.opacity < 100;
    }
    state.overlays.iter().any(|o| {
        label(o.id) == name
            && o.opacity < 100
            && o.background != Background::None
            && matches!(o.content, Content::Text { .. })
    })
}

/// Sets the blur of every overlay window. The caller holds [`SYNC`].
#[cfg(windows)]
fn apply_blur(app: &AppHandle) {
    let state = snapshot(app);
    let settled = lock(&SETTLED).clone();
    for (name, window) in app.webview_windows() {
        if name != COUNTER && !name.starts_with(OVERLAY_PREFIX) {
            continue;
        }
        // In the move mode the window is bigger than the plate.
        let on = !in_move_mode() && settled.contains(&name) && has_glass(&state, &name);
        let radius = window.scale_factor().map_or(RADIUS, |s| RADIUS * s).round() as i32;
        match window.hwnd() {
            Ok(handle) => input::set_blur(handle.0 as isize, on, radius),
            Err(error) => report(Err(error)),
        }
    }
}

/// Development on Linux has nothing to blur with.
#[cfg(not(windows))]
fn apply_blur(_app: &AppHandle) {}

/// Transparent and click-through; the page draws it and reports its size.
fn create(app: &AppHandle, name: &str) -> tauri::Result<()> {
    let (width, height) = lock(&SIZES).get(name).copied().unwrap_or(FIRST_SIZE);
    let window = WebviewWindowBuilder::new(app, name, WebviewUrl::App("index.html".into()))
        .title("Tools Support overlay")
        .inner_size(width, height)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build()?;
    fade_only(&window)?;
    // Placed before it is seen, so it does not jump.
    place_all(app);
    // In this order: Linux, used for development, can't do the second on a
    // window that was never shown.
    window.show()?;
    window.set_ignore_cursor_events(true)
}

pub fn resize(window: &WebviewWindow, width: f64, height: f64) -> tauri::Result<()> {
    // `clamp` passes "not a number" through.
    if !(width.is_finite() && height.is_finite()) {
        return Ok(());
    }
    let size = (width.clamp(20.0, 1600.0), height.clamp(20.0, 1200.0));
    let _guard = lock(&SYNC);
    // The move mode makes a window bigger for its hint; that size is not kept.
    if !in_move_mode() {
        lock(&SIZES).insert(window.label().to_owned(), size);
    }
    window.set_size(LogicalSize::new(size.0, size.1))?;
    place_all(window.app_handle());
    // The cut corners of Windows 10 follow the size.
    apply_blur(window.app_handle());
    Ok(())
}

fn area(monitor: &Monitor) -> Area {
    // Without the taskbar.
    let work = monitor.work_area();
    Area {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width as i32,
        height: work.size.height as i32,
    }
}

/// Puts every overlay window where it belongs. The caller holds [`SYNC`].
fn place_all(app: &AppHandle) {
    // A window being dragged by the user stays where it is.
    if in_move_mode() {
        return;
    }
    let Ok(Some(primary)) = app.primary_monitor() else {
        return;
    };
    let screens: Vec<Area> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(area)
        .collect();
    let sizes = lock(&SIZES).clone();
    let windows: Vec<(String, Position)> = {
        let state = app.state::<App>();
        let store = state.store();
        let counter = store.settings.counter;
        // A counter that was switched off keeps its place free, so nothing
        // else moves when it is switched off and on again.
        let counter =
            (counter.enabled || sizes.contains_key(COUNTER)).then(|| (COUNTER.to_owned(), counter.position));
        let overlays = store
            .overlays
            .iter()
            .filter(|o| o.enabled)
            .map(|o| (label(o.id), o.position));
        counter.into_iter().chain(overlays).collect()
    };
    let scale = primary.scale_factor();
    let pixels = |logical: f64| (logical * scale).round() as i32;
    let layout: Vec<(Position, (i32, i32))> = windows
        .iter()
        .map(|(name, position)| {
            let (width, height) = sizes.get(name).copied().unwrap_or(FIRST_SIZE);
            (*position, (pixels(width), pixels(height)))
        })
        .collect();
    let spots = arrange(area(&primary), &screens, pixels(MARGIN), pixels(GAP), &layout);
    for ((name, _), (x, y)) in windows.iter().zip(spots) {
        let Some(window) = app.get_webview_window(name) else {
            continue;
        };
        let target = PhysicalPosition::new(x, y);
        if window.outer_position().ok() != Some(target) {
            report(window.set_position(target));
        }
    }
}

/// Lets the user drag overlays with the mouse; Enter saves, Esc puts them back.
pub fn set_move_mode(app: &AppHandle, on: bool, save: bool) -> Result<(), String> {
    close_menu(app);
    let windows: Vec<WebviewWindow> = app
        .webview_windows()
        .into_iter()
        .filter(|(name, _)| name == COUNTER || name.starts_with(OVERLAY_PREFIX))
        .map(|(_, window)| window)
        .collect();
    // With nothing to drag the mode would only swallow Enter and Esc.
    if on && windows.is_empty() {
        return Err(tr("Включите счётчик или оверлей, чтобы его переместить").into());
    }
    let was_on = MOVING.swap(on, Ordering::SeqCst);
    for window in &windows {
        report(window.set_ignore_cursor_events(!on));
        report(window.set_focusable(on));
    }
    report(app.emit(MOVE_MODE_EVENT, on));
    {
        let _guard = lock(&SYNC);
        apply_blur(app);
    }
    if on {
        // A program that holds the mouse would block dragging; take its focus.
        if !was_on {
            BEFORE_MOVE.store(input::focused_window(), Ordering::SeqCst);
            *lock(&MOVE_FROM) = windows
                .iter()
                .filter_map(|w| Some((w.label().to_owned(), w.outer_position().ok()?)))
                .collect();
        }
        if let Some(window) = windows.first() {
            report(window.set_focus());
        }
        return Ok(());
    }
    if was_on {
        input::focus_window(BEFORE_MOVE.load(Ordering::SeqCst));
    }
    let from = std::mem::take(&mut *lock(&MOVE_FROM));
    // Only dragged windows are pinned to a spot; the others stay arranged.
    let moved: Vec<(String, Position)> = windows
        .iter()
        .filter_map(|w| {
            let at = w.outer_position().ok()?;
            let stayed = from
                .iter()
                .any(|(name, before)| name == w.label() && *before == at);
            (!stayed).then(|| (w.label().to_owned(), Position::At { x: at.x, y: at.y }))
        })
        .collect();
    if !(was_on && save) || moved.is_empty() {
        let _guard = lock(&SYNC);
        place_all(app);
        return Ok(());
    }
    change(app, |store| {
        let mut settings = store.settings.clone();
        let mut overlays = store.overlays.clone();
        for (name, position) in moved {
            if name == COUNTER {
                settings.counter.position = position;
            } else if let Some(overlay) = overlays.iter_mut().find(|o| label(o.id) == name) {
                overlay.position = position;
            }
        }
        store.set_settings(settings)?;
        store.set_overlays(overlays)
    })
}

#[cfg_attr(not(windows), allow(dead_code))]
pub fn toggle_menu(app: &AppHandle) {
    if menu_is_open(app) {
        close_menu(app);
    } else {
        report(open_menu(app));
    }
}

/// Closes the menu and gives the focus back. The window is only hidden, so it
/// opens again at once; pinned panes stay as a click-through picture.
pub fn close_menu(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MENU) else {
        return;
    };
    let was_active = MENU_ACTIVE.swap(false, Ordering::SeqCst);
    let keep = app.state::<App>().store().settings.menu.has_pinned();
    // Clicks and keys go back at once; the picture fades out before it is hidden.
    report(window.set_ignore_cursor_events(true));
    report(window.set_focusable(false));
    report(app.emit_to(MENU, MENU_EVENT, false));
    if !keep {
        thread::spawn(move || {
            thread::sleep(MENU_FADE);
            let _guard = lock(&SYNC);
            // Unless it was opened again meanwhile.
            if !MENU_ACTIVE.load(Ordering::SeqCst) {
                report(window.hide());
            }
        });
    }
    if was_active {
        input::focus_window(BEFORE_MENU.load(Ordering::SeqCst));
    }
}

pub fn menu_is_active() -> bool {
    MENU_ACTIVE.load(Ordering::SeqCst)
}

/// Stops Windows from growing the window in; the page fades itself.
fn fade_only(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(windows)]
    input::no_transitions(window.hwnd()?.0 as isize);
    #[cfg(not(windows))]
    let _ = window;
    Ok(())
}

fn create_menu(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, MENU, WebviewUrl::App("index.html".into()))
        .title("Tools Support menu")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .build()?;
    fade_only(&window)?;
    cover_screen(&window)?;
    Ok(window)
}

fn cover_screen(window: &WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.primary_monitor()? {
        window.set_position(*monitor.position())?;
        window.set_size(*monitor.size())?;
    }
    Ok(())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn open_menu(app: &AppHandle) -> tauri::Result<()> {
    let _guard = lock(&SYNC);
    BEFORE_MENU.store(input::focused_window(), Ordering::SeqCst);
    let window = match app.get_webview_window(MENU) {
        Some(window) => window,
        None => create_menu(app)?,
    };
    MENU_ACTIVE.store(true, Ordering::SeqCst);
    // The screen may have changed since the window was made.
    cover_screen(&window)?;
    window.set_focusable(true)?;
    window.set_ignore_cursor_events(false)?;
    window.show()?;
    app.emit_to(MENU, MENU_EVENT, true)?;
    #[cfg(windows)]
    {
        let handle = window.hwnd()?.0 as isize;
        // Queued behind `show`, on the thread that owns the window.
        window.run_on_main_thread(move || input::take_focus(handle))?;
    }
    window.set_focus()
}

fn report(result: tauri::Result<()>) {
    if let Err(error) = result {
        eprintln!("overlay window: {error}");
    }
}
