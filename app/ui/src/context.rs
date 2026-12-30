// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! State shared by every screen.

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Serialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::pin::Pin;
use ts_core::api::{Account, NOTICE_EVENT, STATE_EVENT, State};
use ts_core::i18n;
use ts_core::settings::Settings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Route {
    Home,
    Overlays,
    Binds,
    Triggers,
    Tickets,
    Faq,
    Team,
    Documentation,
    Settings(SettingsPage),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsPage {
    Account,
    Personalization,
    Actions,
    Backup,
}

type Job = Pin<Box<dyn Future<Output = ()>>>;

thread_local! {
    /// Commands waiting for their turn; `None` while nothing runs.
    static QUEUE: RefCell<Option<VecDeque<Job>>> = const { RefCell::new(None) };
}

/// Runs jobs strictly one after another. The backend works on several threads, so
/// two saves sent together could land in the wrong order and the older one win.
fn in_turn(job: Job) {
    let first = QUEUE.with_borrow_mut(|queue| {
        if let Some(waiting) = queue {
            waiting.push_back(job);
            None
        } else {
            *queue = Some(VecDeque::new());
            Some(job)
        }
    });
    let Some(mut job) = first else { return };
    spawn_local(async move {
        loop {
            job.await;
            let next = QUEUE.with_borrow_mut(|queue| {
                let next = queue.as_mut().and_then(VecDeque::pop_front);
                if next.is_none() {
                    *queue = None;
                }
                next
            });
            match next {
                Some(next) => job = next,
                None => return,
            }
        }
    });
}

#[derive(Clone, Copy)]
pub struct App {
    pub state: RwSignal<State>,
    /// `false` until the first answer from the backend.
    pub ready: RwSignal<bool>,
    pub route: RwSignal<Route>,
    pub message: RwSignal<Option<String>>,
    /// Step of the first run tour, while it is on.
    pub guide: RwSignal<Option<usize>>,
    /// Text the FAQ page starts with, set by the search.
    pub faq_query: RwSignal<String>,
}

impl App {
    /// Creates the context and starts following the backend.
    pub fn provide() -> Self {
        let app = Self {
            state: RwSignal::new(State::default()),
            ready: RwSignal::new(false),
            route: RwSignal::new(Route::Home),
            message: RwSignal::new(None),
            guide: RwSignal::new(None),
            faq_query: RwSignal::new(String::new()),
        };
        provide_context(app);
        ipc::listen(STATE_EVENT, move |state: State| app.accept(state));
        ipc::listen(NOTICE_EVENT, move |text: String| app.message.set(Some(text)));
        spawn_local(async move {
            match ipc::invoke::<State>("load", json!({})).await {
                Ok(state) => {
                    app.message
                        .set((!state.warnings.is_empty()).then(|| state.warnings.join("\n")));
                    app.accept(state);
                    app.ready.set(true);
                }
                Err(error) => app.message.set(Some(error)),
            }
        });
        app
    }

    /// The language goes first: whatever the new state redraws already reads it.
    fn accept(self, state: State) {
        i18n::set(state.settings.language);
        self.state.set(state);
    }

    pub fn expect() -> Self {
        expect_context()
    }

    /// Runs a command after the ones before it; a failure is shown to the user.
    pub fn run(self, command: &'static str, args: impl Serialize + 'static) {
        in_turn(Box::pin(async move {
            if let Err(error) = ipc::invoke::<Value>(command, args).await {
                self.message.set(Some(error));
            }
        }));
    }

    /// Changes one or more settings and saves all of them.
    pub fn update_settings(self, change: impl FnOnce(&mut Settings)) {
        // Saving before the first answer would overwrite the file with defaults.
        if !self.ready.get_untracked() {
            return;
        }
        let mut settings = self.state.with_untracked(|s| s.settings.clone());
        change(&mut settings);
        // Shown at once; the backend confirms with a state event.
        i18n::set(settings.language);
        self.state.update(|s| s.settings = settings.clone());
        self.run("save_settings", json!({ "settings": settings }));
    }

    /// Who is signed in. Keeps the last person while signing out, so the page does
    /// not go blank before it has dissolved.
    pub fn account(self) -> Memo<Account> {
        Memo::new(move |last: Option<&Account>| {
            self.state
                .with(|s| s.account.clone())
                .or_else(|| last.cloned())
                .unwrap_or_default()
        })
    }

    /// A part of the state that redraws its readers only when it changes.
    pub fn select<T>(self, part: impl Fn(&State) -> T + Send + Sync + 'static) -> Memo<T>
    where
        T: Clone + PartialEq + Send + Sync + 'static,
    {
        Memo::new(move |_| self.state.with(&part))
    }
}
