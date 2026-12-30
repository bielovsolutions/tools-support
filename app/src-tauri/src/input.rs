// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Connects the global keyboard hook to the trigger engine. Windows only; on
//! other systems the app runs without it (used for development).

#[cfg(not(windows))]
mod platform {
    use crate::store::Live;
    use std::sync::{Arc, Mutex};
    use tauri::AppHandle;

    pub fn start(_app: AppHandle, _live: Arc<Mutex<Live>>) {}

    pub fn insert(_response: String) {}

    pub fn focused_window() -> isize {
        0
    }

    pub fn focus_window(_handle: isize) {}

    pub fn set_recording(_on: bool) {}

    pub fn is_elevated() -> bool {
        false
    }

    pub fn restart_elevated() -> std::io::Result<()> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

#[cfg(windows)]
mod platform {
    use crate::store::Live;
    use crate::{change, overlays};
    use chrono::Utc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
    use std::time::Duration;
    use std::{env, thread};
    use tauri::{AppHandle, Emitter};
    use ts_core::api::NOTICE_EVENT;
    use ts_core::i18n::{tr, trf};
    use ts_core::input::{Action, is_unsafe_target};
    use ts_core::settings::Hotkey;
    use ts_core::trigger::{Decision, Expansion};
    use ts_platform::keyboard::KeyPress;
    use ts_platform::{inject, keyboard, process, window};

    pub use process::{is_elevated, restart_elevated};
    pub use ts_platform::blur::set as set_blur;
    pub use window::{
        focus as focus_window, foreground as focused_window, no_transitions, take as take_focus,
    };

    /// Lets the menu hand a response to the typing thread.
    static JOBS: OnceLock<Sender<Job>> = OnceLock::new();
    /// Time for the program to take the focus back after the menu closes.
    const FOCUS_PAUSE_MS: u64 = 200;

    /// Types a trigger's response into the focused window.
    pub fn insert(response: String) {
        if let Some(jobs) = JOBS.get() {
            // The worker only disappears when the app is exiting.
            let _ = jobs.send(Job::Insert(response));
        }
    }

    /// How long to wait for a longer trigger in the "no space" mode.
    const LONGER_WORD_PAUSE: Duration = Duration::from_millis(350);
    const VK_RETURN: u32 = 0x0D;
    const VK_ESCAPE: u32 = 0x1B;

    enum Job {
        Type(Vec<Action>),
        /// A trigger chosen in the quick menu.
        Insert(String),
        Notice(String),
        /// Fire the current word unless another key arrives first.
        Wait(u64),
        Tickets(i32),
        ToggleMenu,
        EndMove {
            save: bool,
        },
    }

    /// The key binds page is waiting for a key.
    static RECORDING: AtomicBool = AtomicBool::new(false);

    pub fn set_recording(on: bool) {
        RECORDING.store(on, Ordering::SeqCst);
    }

    fn lock(live: &Mutex<Live>) -> MutexGuard<'_, Live> {
        live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn start(app: AppHandle, live: Arc<Mutex<Live>>) {
        let (jobs, queue) = mpsc::channel();
        // `start` runs once; a second sender would simply be ignored.
        let _ = JOBS.set(jobs.clone());
        // Counts key presses, to tell whether a pause was really a pause.
        let presses = Arc::new(AtomicU64::new(0));
        {
            let (live, presses) = (live.clone(), presses.clone());
            thread::spawn(move || work(&app, &live, &presses, &queue));
        }
        thread::spawn(move || {
            let own = env::current_exe()
                .ok()
                .and_then(|p| Some(p.file_name()?.to_string_lossy().to_lowercase()));
            let handler = move |press: KeyPress| handle(&live, &presses, &jobs, own.as_deref(), press);
            if let Err(error) = keyboard::run(handler) {
                eprintln!("keyboard hook: {error}");
            }
        });
    }

    /// Runs inside the hook: decides and returns at once. `true` blocks the key.
    fn handle(
        live: &Mutex<Live>,
        presses: &AtomicU64,
        jobs: &Sender<Job>,
        own: Option<&str>,
        press: KeyPress,
    ) -> bool {
        let send = |job| {
            // The worker only disappears when the app is exiting.
            let _ = jobs.send(job);
        };
        if overlays::in_move_mode() && matches!(press.vk, VK_RETURN | VK_ESCAPE) {
            send(Job::EndMove {
                save: press.vk == VK_RETURN,
            });
            return true;
        }

        let is = |hotkey: Option<Hotkey>| {
            hotkey.is_some_and(|h| {
                (h.key, h.ctrl, h.alt, h.shift) == (press.vk, press.ctrl, press.alt, press.shift)
            })
        };
        let hotkeys = lock(live).hotkeys.clone();
        let (add, remove, menu) = (
            is(hotkeys.ticket_add),
            is(hotkeys.ticket_remove),
            is(hotkeys.menu_key),
        );
        // While a bind is being recorded in our window, the page needs the key.
        let recording = || {
            RECORDING.load(Ordering::SeqCst)
                && own.is_some()
                && window::foreground_process().as_deref() == own
        };
        if (add || remove || menu) && !recording() {
            // A held key counts once, but stays ours.
            if !press.repeat {
                send(match (add, remove) {
                    (true, _) => Job::Tickets(1),
                    (_, true) => Job::Tickets(-1),
                    _ => Job::ToggleMenu,
                });
            }
            return true;
        }

        let Some(input) = press.input else { return false };
        let number = presses.fetch_add(1, Ordering::SeqCst) + 1;
        let decision = lock(live).engine.handle(input);
        // Never rewrite text inside our own windows, e.g. the trigger editor.
        let excluded = || {
            window::foreground_process()
                .is_some_and(|name| Some(name.as_str()) == own || is_unsafe_target(&name))
        };
        match decision {
            Decision::Expand(expansion) if !excluded() => match render(&lock(live), &expansion) {
                Ok(actions) => {
                    send(Job::Type(actions));
                    true
                }
                // The key passes, so nothing the user typed is lost.
                Err(reason) => {
                    send(Job::Notice(reason));
                    false
                }
            },
            Decision::Wait if !excluded() => {
                send(Job::Wait(number));
                false
            }
            _ => false,
        }
    }

    fn render(live: &Live, expansion: &Expansion) -> Result<Vec<Action>, String> {
        expansion
            .actions(live.gender, &live.contacts)
            .map_err(|e| trf!("Триггер не сработал: {}. Заполните контакты в настройках.", e))
    }

    fn work(app: &AppHandle, live: &Mutex<Live>, presses: &AtomicU64, queue: &Receiver<Job>) {
        let mut waiting = None;
        loop {
            let job = match waiting {
                None => queue.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(_) => queue.recv_timeout(LONGER_WORD_PAUSE),
            };
            match job {
                Ok(Job::Type(actions)) => type_response(app, &actions),
                Ok(Job::Insert(response)) => {
                    let rendered = render(&lock(live), &Expansion { erase: 0, response });
                    match rendered {
                        Ok(actions) => {
                            thread::sleep(Duration::from_millis(FOCUS_PAUSE_MS));
                            // The quick menu must not type where typed triggers would not.
                            if window::foreground_process().is_some_and(|p| is_unsafe_target(&p)) {
                                notify(
                                    app,
                                    tr("В командную строку, поиск и проводник ответы не вставляются."),
                                );
                            } else {
                                type_response(app, &actions);
                            }
                        }
                        Err(reason) => notify(app, &reason),
                    }
                }
                Ok(Job::Notice(message)) => notify(app, &message),
                Ok(Job::Wait(number)) => waiting = Some(number),
                Ok(Job::Tickets(delta)) => count(app, delta),
                Ok(Job::ToggleMenu) => overlays::toggle_menu(app),
                Ok(Job::EndMove { save }) => {
                    if let Err(error) = overlays::set_move_mode(app, false, save) {
                        eprintln!("move mode: {error}");
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    if waiting.take() == Some(presses.load(Ordering::SeqCst)) {
                        let found = {
                            let mut live = lock(live);
                            let expansion = live.engine.timeout();
                            expansion.map(|e| render(&live, &e))
                        };
                        match found {
                            Some(Ok(actions)) => type_response(app, &actions),
                            Some(Err(reason)) => notify(app, &reason),
                            None => {}
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Every trigger that was typed to the end is one ticket.
    fn type_response(app: &AppHandle, actions: &[Action]) {
        match inject::perform(actions) {
            Ok(()) => count(app, 1),
            Err(error) => notify(
                app,
                &trf!(
                    "Ввод прерван: {}. Если программа запущена от администратора, запустите от него и приложение.",
                    error
                ),
            ),
        }
    }

    fn notify(app: &AppHandle, message: &str) {
        if let Err(error) = app.emit(NOTICE_EVENT, message) {
            eprintln!("notice: {error}");
        }
    }

    fn count(app: &AppHandle, delta: i32) {
        if let Err(error) = change(app, |store| store.add_tickets(Utc::now(), delta)) {
            eprintln!("tickets: {error}");
        }
    }
}

pub use platform::{
    focus_window, focused_window, insert, is_elevated, restart_elevated, set_recording, start,
};
#[cfg(windows)]
pub use platform::{no_transitions, set_blur, take_focus};
