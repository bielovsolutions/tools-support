// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The team as the signed-in person may see it. The backend decides who sees and
//! changes what; this page only offers what it allows.

use super::account::{group_name, initials, role_name};
use crate::components::{
    CopyButton, Dropdown, Icon, Modal, PageHead, SectionHead, Segmented, Shares, Stat, turns,
};
use crate::context::App;
use crate::pages::clock;
use crate::{format, icons, ipc};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::api::{MemberInfo, Request, TokenInfo};
use ts_core::i18n::{plural, tr, trf};
use ts_core::team::{GROUPS, Role, UNUSED_DAYS};
use ts_core::tickets::moscow;

#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    None,
    /// The edited member, or `None` for a new one.
    Edit(Option<MemberInfo>),
    Remove(MemberInfo),
    /// A token just made for the person of this name.
    Given(String, String),
}

#[component]
pub fn Team() -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let account = app.account();
    let day = Memo::new(move |_| app.state.with(|s| s.ledger.day(today.get())));
    // The own row carries the real count of this computer.
    let everyone = Memo::new(move |_| {
        let count = day.with(|d| d.count);
        account.with(|a| {
            let mut all = a.members.clone();
            for member in &mut all {
                if member.id == a.id {
                    member.today = Some(count);
                }
            }
            all
        })
    });
    let presence = RwSignal::new(0usize);
    let query = RwSignal::new(String::new());
    let role = RwSignal::new(0usize);
    let rows = Memo::new(move |_| {
        let needle = query.get().trim().to_lowercase();
        let (presence, role) = (presence.get(), role.get());
        everyone
            .get()
            .into_iter()
            .filter(|m| presence == 0 || m.online == (presence == 1))
            .filter(|m| role == 0 || m.role as usize == role - 1)
            .filter(|m| m.name.to_lowercase().contains(&needle))
            .collect::<Vec<_>>()
    });
    let turn = turns(move || {
        presence.track();
        role.track();
    });
    let may_create = Memo::new(move |_| account.with(|a| !a.may_give.is_empty()));

    let dialog = RwSignal::new(Dialog::None);
    let total = move || everyone.with(|all| all.len() as u64);
    let online = move || everyone.with(|all| all.iter().filter(|m| m.online).count() as u64);
    let invited = move || everyone.with(|all| all.iter().filter(|m| m.waiting).count() as u64);
    let tickets = move || everyone.with(|all| all.iter().filter_map(|m| m.today).map(u64::from).sum::<u64>());
    let norm = move || day.with(|d| d.norm);
    let reached = move || {
        let norm = norm();
        everyone.with(|all| {
            all.iter()
                .filter(|m| norm > 0 && m.today.is_some_and(|n| n >= norm))
                .count() as u64
        })
    };
    let counted = move || everyone.with(|all| all.iter().filter(|m| m.today.is_some()).count() as u64);
    let by_role = Signal::derive(move || {
        everyone.with(|all| {
            [Role::Lead, Role::Senior, Role::Agent]
                .map(|role| {
                    (
                        role_name(role).to_owned(),
                        all.iter().filter(|m| m.role == role).count() as u64,
                    )
                })
                .to_vec()
        })
    });
    let bars = move || {
        everyone.with(|all| {
            let shown = all
                .iter()
                .filter_map(|m| m.today.map(|n| (m.name.clone(), n)))
                .collect::<Vec<_>>();
            let top = shown.iter().map(|(_, n)| *n).max().unwrap_or(0).max(1);
            shown
                .into_iter()
                .map(|(name, n)| {
                    let height = (u64::from(n) * 100 / u64::from(top)).max(6);
                    let hint = format!("{name}: {}", format::number(n));
                    view! { <i class:some={n > 0} style:height=format!("{height}%") title=hint></i> }
                })
                .collect_view()
        })
    };
    let role_options = Signal::derive(|| {
        std::iter::once(tr("Все роли"))
            .chain([Role::Agent, Role::Senior, Role::Lead].map(role_name))
            .map(str::to_owned)
            .collect()
    });

    let row = move |member: MemberInfo| {
        let me = account.with_untracked(|a| a.id == member.id);
        let count = member.today;
        let share = move || {
            let norm = norm().max(1);
            format!(
                "{}%",
                count.map_or(0, |n| (u64::from(n) * 100 / u64::from(norm)).min(100))
            )
        };
        let (dot, status) = match (member.waiting, member.expired, member.online) {
            (_, true, _) => ("warning", tr("Токен просрочен")),
            (true, false, _) => ("off", tr("Ещё не входил")),
            (_, _, true) => ("success", tr("В сети")),
            _ => ("off", tr("Не в сети")),
        };
        let shift = if member.role == Role::Lead {
            tr("все смены")
        } else {
            group_name(member.group)
        };
        let actions = member.manages.then(|| {
            let (edited, removed) = (member.clone(), member.clone());
            let remove_title = tr("Убрать из команды");
            view! {
                <button type="button" class="icon-btn plain" title=tr("Изменить") aria-label=trf!("Изменить «{}»", member.name) on:click=move |_| dialog.set(Dialog::Edit(Some(edited.clone())))>
                    <Icon svg=icons::PEN_14 />
                </button>
                <button type="button" class="icon-btn plain" title=remove_title aria-label=format!("{remove_title} «{}»", member.name) on:click=move |_| dialog.set(Dialog::Remove(removed.clone()))>
                    <Icon svg=icons::TRASH_14 />
                </button>
            }
        });
        view! {
            <div class="tr">
                <div class="who">
                    <span class="avatar" class:on=me>{initials(&member.name)}</span>
                    <div class="two">
                        <b class="ellipsis">{member.name.clone()}{me.then_some(tr(" (вы)"))}</b>
                        {member.token.as_ref().map(|t| view! { <small class="ellipsis" title=given_by(t)>{trf!("токен …{}", t.tail)}</small> })}
                    </div>
                </div>
                <div class="two">
                    <span class="ellipsis">{role_name(member.role)}</span>
                    <small class="ellipsis">{shift}</small>
                </div>
                <div class="usage">
                    {match count {
                        Some(n) => view! {
                            <span class="meter"><i style:width=share></i></span>
                            <span class="muted">{format::number(n)}</span>
                        }.into_any(),
                        None => view! { <span class="muted" title=tr("Тикеты видят только вышестоящие")>{tr("скрыто")}</span> }.into_any(),
                    }}
                </div>
                <span class="status"><i class=format!("dot {dot}")></i>{status}</span>
                <div class="row-actions">{actions}</div>
            </div>
        }
    };
    let close = Callback::new(move |()| dialog.set(Dialog::None));
    let modal = move || match dialog.get() {
        Dialog::None => ().into_any(),
        Dialog::Edit(old) => view! { <Edit old dialog close /> }.into_any(),
        Dialog::Given(name, token) => view! { <Given name token close /> }.into_any(),
        Dialog::Remove(member) => view! { <Remove member close /> }.into_any(),
    };

    view! {
        <PageHead
            title=tr("Команда")
            summary=Signal::derive(move || trf!("{} {} · в сети {}", total(), plural(total(), "человек|человека|человек"), online()))
        />
        <div class="toolbar-row">
            <Segmented options=vec![tr("Все"), tr("В сети"), tr("Не в сети")] selected=presence on_pick=Callback::new(move |i| presence.set(i)) />
            <label class="search-field">
                <Icon svg=icons::SEARCH_12 />
                <input class="grow" placeholder=tr("Имя") on:input=move |ev| query.set(event_target_value(&ev)) />
            </label>
            <div class="filter">
                <Dropdown options=role_options selected=role on_pick=Callback::new(move |i| role.set(i)) label=tr("Роль") />
            </div>
            <span class="grow"></span>
            <Show when=move || may_create.get()>
                <button type="button" class="btn primary" on:click=move |_| dialog.set(Dialog::Edit(None))>
                    <span class="plus">"+"</span>{tr("Создать токен")}
                </button>
            </Show>
        </div>
        <SectionHead title=tr("Обзор") meta=Signal::stored(tr("сегодня").to_owned()) />
        <div class="overview">
            <section class="card hero">
                <div class="hero-head">
                    <span>{move || if may_create.get() { tr("Тикеты команды") } else { tr("Ваши тикеты") }}</span>
                    <span class="hero-pill"><i class="dot"></i>{move || trf!("в сети {}", online())}</span>
                </div>
                <div class="hero-bars few">{bars}</div>
                <div class="hero-value">
                    <b>{move || format::number(tickets())}</b>
                    <span>{tr("за сегодня")}</span>
                </div>
            </section>
            <section class="card share-card">
                <span class="card-label">{tr("По ролям")}</span>
                <Shares items=by_role />
            </section>
            <div class="stat-col">
                <Stat label=tr("Норма есть") value=Signal::derive(move || reached().to_string()) note=Signal::derive(move || trf!("из {}", counted())) />
                <Stat label=tr("Новые токены") value=Signal::derive(move || invited().to_string()) note=Signal::stored(tr("ждут входа").to_owned()) />
            </div>
        </div>
        <SectionHead
            title=tr("Участники")
            meta=Signal::derive(move || trf!("показано {} из {}", rows.with(Vec::len), total()))
        />
        <div class="stage" class:turn-a=move || turn.get() % 2 == 1 class:turn-b=move || { turn.get() > 0 && turn.get() % 2 == 0 } class:held=move || presence.get() != 0 || role.get() != 0 || !query.with(String::is_empty)>
        <section class="card table team-table">
            <div class="tr th">
                <span>{tr("Сотрудник")}</span>
                <span>{tr("Роль и смена")}</span>
                <span>{tr("Тикеты сегодня")}</span>
                <span>{tr("Статус")}</span>
                <span></span>
            </div>
            <For
                each=move || rows.get()
                key=|m| (m.id.clone(), m.name.clone(), m.role, m.group, m.today, m.token.as_ref().map(|t| t.tail.clone()), (m.online, m.waiting, m.expired, m.manages))
                children=row
            />
            {move || rows.with(Vec::is_empty).then(|| view! { <p class="table-empty">{tr("Никого не нашлось. Проверьте запрос или фильтры.")}</p> })}
        </section>
        </div>
        {modal}
    }
}

fn given_by(token: &TokenInfo) -> String {
    let date = format::day_month(moscow(token.at).date_naive());
    if token.by.is_empty() {
        trf!("Создан сервером {}", date)
    } else {
        trf!("Выдал: {}, {}", token.by, date)
    }
}

/// Asks for a change in the team. Gives the token to `done` when one was made, shows
/// why not otherwise.
fn send(request: Request, error: RwSignal<String>, done: impl FnOnce(Option<String>) + 'static) {
    spawn_local(async move {
        match ipc::invoke::<Option<String>>("team", json!({ "request": request })).await {
            Ok(token) => done(token),
            Err(text) => {
                error.try_set(text);
            }
        }
    });
}

#[component]
fn Remove(member: MemberInfo, close: Callback<()>) -> impl IntoView {
    let error = RwSignal::new(String::new());
    let text = trf!("{}: токен сразу перестанет работать.", member.name);
    let remove = move |_| {
        let id = member.id.clone();
        send(Request::Remove { id }, error, move |_| {
            close.try_run(());
        });
    };
    view! {
        <Modal title=tr("Убрать из команды?") on_close=close width=420>
            <p class="modal-text">{text}</p>
            <p class="form-error" role="alert">{move || error.get()}</p>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn danger" on:click=remove>{tr("Убрать")}</button>
            </div>
        </Modal>
    }
}

/// The only moment a token can be seen.
#[component]
fn Given(name: String, token: String, close: Callback<()>) -> impl IntoView {
    view! {
        <Modal title=tr("Токен создан") on_close=close width=460>
            <p class="modal-text">{trf!("{}: передайте этот токен лично. Он показывается один раз.", name)}</p>
            <div class="token-row">
                <code class="input token">{token.clone()}</code>
                <CopyButton text=token />
            </div>
            <p class="note-line">{trf!("Первый раз войти по нему нужно за {} дней. Потерянный токен можно заменить новым.", UNUSED_DAYS)}</p>
            <div class="modal-foot">
                <button type="button" class="btn primary" on:click=move |_| close.run(())>{tr("Готово")}</button>
            </div>
        </Modal>
    }
}

/// A new member, or changes to one.
#[component]
fn Edit(old: Option<MemberInfo>, dialog: RwSignal<Dialog>, close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    let (roles, own_group, lead) = app.state.with_untracked(|s| {
        s.account.as_ref().map_or_else(
            || (Vec::new(), 0, false),
            |a| (a.may_give.clone(), a.group, a.role == Role::Lead),
        )
    });
    let name = RwSignal::new(old.as_ref().map(|m| m.name.clone()).unwrap_or_default());
    let role = RwSignal::new(
        old.as_ref()
            .and_then(|m| roles.iter().position(|r| *r == m.role))
            .unwrap_or(0),
    );
    let group = RwSignal::new(old.as_ref().map_or(own_group, |m| m.group));
    let error = RwSignal::new(String::new());
    let id = old.map(|m| m.id);
    let editing = id.is_some();
    let options = roles.iter().map(|r| role_name(*r).to_owned()).collect::<Vec<_>>();
    let chosen = { Signal::derive(move || roles.get(role.get()).copied()) };
    // A token replaces the dialog, everything else just closes it.
    let done = move |token: Option<String>| match token {
        Some(token) => {
            if let Some(name) = name.try_get_untracked() {
                dialog.set(Dialog::Given(name.trim().to_owned(), token));
            }
        }
        None => {
            close.try_run(());
        }
    };
    let submit = {
        let id = id.clone();
        move |event: ev::SubmitEvent| {
            event.prevent_default();
            let Some(role) = chosen.get_untracked() else {
                return;
            };
            let (name, group) = (name.get_untracked(), group.get_untracked());
            let request = match id.clone() {
                Some(id) => Request::Edit {
                    id,
                    name,
                    role,
                    group,
                },
                None => Request::Create { name, role, group },
            };
            send(request, error, done);
        }
    };
    let renew = id.map(|id| {
        let sure = RwSignal::new(false);
        view! {
            <button
                type="button"
                class="btn ghost left"
                on:click=move |_| {
                    if sure.get_untracked() {
                        send(Request::Renew { id: id.clone() }, error, done);
                    } else {
                        sure.set(true);
                    }
                }
            >
                {move || if sure.get() { tr("Старый отключится. Заменить?") } else { tr("Новый токен") }}
            </button>
        }
    });
    let shift = move || {
        if chosen.get() == Some(Role::Lead) {
            view! { <p class="fixed-value">{tr("Все смены")}</p> }.into_any()
        } else if lead {
            view! { <Dropdown options=Signal::stored(GROUPS.map(|name| tr(name).to_owned()).to_vec()) selected=group on_pick=Callback::new(move |i| group.set(i)) label=tr("Смена") /> }.into_any()
        } else {
            view! { <p class="fixed-value">{group_name(own_group)}</p> }.into_any()
        }
    };
    let title = if editing {
        tr("Участник")
    } else {
        tr("Новый токен")
    };
    view! {
        <Modal title=title on_close=close width=440>
            <form class="member-form" on:submit=submit>
                <label class="field">
                    <span class="label">{tr("Имя и фамилия")}</span>
                    <input class="input" maxlength="40" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
                <div class="field">
                    <span class="label">{tr("Роль")}</span>
                    <Dropdown options=Signal::stored(options) selected=role on_pick=Callback::new(move |i| role.set(i)) label=tr("Роль") />
                </div>
                <div class="field">
                    <span class="label">{tr("Смена")}</span>
                    {shift}
                </div>
                {move || (chosen.get() == Some(Role::Lead)).then(|| view! { <p class="note-line">{tr("Руководитель видит всю команду, создаёт и отключает любые токены, в том числе других руководителей.")}</p> })}
                <p class="form-error" role="alert">{move || error.get()}</p>
                <div class="modal-foot">
                    {renew}
                    <button type="button" class="btn ghost" on:click=move |_| close.run(())>{tr("Отмена")}</button>
                    <button type="submit" class="btn primary">{if editing { tr("Сохранить") } else { tr("Создать") }}</button>
                </div>
            </form>
        </Modal>
    }
}
