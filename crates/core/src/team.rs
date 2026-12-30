// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The team: who may see, invite, change and remove whom. The server and the app
//! without a server both answer through [`Team::answer`], so the interface cannot
//! get around the rules.
//!
//! People sign in with a token given out by someone above them. Only its digest is
//! kept, so a stolen team file lets nobody in; a lost token is replaced by a new one.
//!
//! An agent reports to the senior of the same shift, a senior to a lead. There may
//! be several leads. Nobody can remove themselves, so one always remains.

use crate::api::{Account, Answer, MemberInfo, Request, TokenInfo};
use crate::i18n::tr;
use crate::tickets::{MAX_COUNT, moscow};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const GROUPS: [&str; 2] = ["Смена А", "Смена Б"];
/// A token nobody signed in with for this long has to be replaced.
pub const UNUSED_DAYS: i64 = 7;
/// The app reports about once a minute.
const ONLINE_SECONDS: i64 = 150;
const MAX_NAME: usize = 40;
const MAX_MEMBERS: usize = 500;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role {
    #[default]
    Agent,
    Senior,
    Lead,
}

/// What is kept of a token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Secret {
    /// SHA-256. The token has 122 random bits, so a slow password hash adds nothing.
    digest: String,
    /// The last characters, to tell tokens apart in the list.
    tail: String,
    by: String,
    at: DateTime<Utc>,
    used: bool,
}

impl Secret {
    fn new(token: &str, by: &str, at: DateTime<Utc>) -> Self {
        Self {
            digest: digest(token),
            tail: token[token.len() - 4..].to_owned(),
            by: by.to_owned(),
            at,
            used: false,
        }
    }

    fn expired(&self, now: DateTime<Utc>) -> bool {
        !self.used && now - self.at > Duration::days(UNUSED_DAYS)
    }
}

fn digest(token: &str) -> String {
    Sha256::digest(token)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// A token from random bytes: UUID version 4, `f29277fc-3837-4e91-8b04-e7e8053bee3d`.
pub fn token_from(mut bytes: [u8; 16]) -> String {
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let mut token = String::with_capacity(36);
    for (i, byte) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            token.push('-');
        }
        token.push_str(&format!("{byte:02x}"));
    }
    token
}

/// The token as typed or pasted, brought to one form.
pub fn clean_token(typed: &str) -> Result<String, TeamError> {
    let token = typed.trim().to_ascii_lowercase();
    let parts: Vec<_> = token.split('-').map(str::len).collect();
    if parts == [8, 4, 4, 4, 12] && token.chars().all(|c| c == '-' || c.is_ascii_hexdigit()) {
        Ok(token)
    } else {
        Err(TeamError::Format)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// Never shown and gives no access: names the member in requests.
    id: String,
    name: String,
    role: Role,
    group: usize,
    secret: Secret,
    /// The first sign-in.
    joined: Option<NaiveDate>,
    /// Reported by the app every minute, so not worth a place in the file.
    #[serde(skip)]
    seen: Option<DateTime<Utc>>,
    #[serde(skip)]
    today: Option<(NaiveDate, u32)>,
}

impl Member {
    fn online(&self, now: DateTime<Utc>) -> bool {
        self.seen
            .is_some_and(|at| now - at < Duration::seconds(ONLINE_SECONDS))
    }

    fn tickets(&self, now: DateTime<Utc>) -> u32 {
        self.today
            .filter(|(day, _)| *day == moscow(now).date_naive())
            .map_or(0, |(_, count)| count)
    }

    /// Whether this person may change or remove `other`.
    fn manages(&self, other: &Self) -> bool {
        self.id != other.id
            && (self.role == Role::Lead || self.role > other.role && self.group == other.group)
    }

    /// Agents and seniors see their shift and the leads; a lead sees everyone.
    fn sees(&self, other: &Self) -> bool {
        self.role == Role::Lead || other.role == Role::Lead || self.group == other.group
    }

    /// Roles this person may give to others.
    fn may_give(&self) -> &'static [Role] {
        match self.role {
            Role::Agent => &[],
            Role::Senior => &[Role::Agent],
            Role::Lead => &[Role::Agent, Role::Senior, Role::Lead],
        }
    }

    fn check_place(&self, role: Role, group: usize) -> Result<(), TeamError> {
        let own_shift = self.role == Role::Lead || group == self.group;
        if self.may_give().contains(&role) && group < GROUPS.len() && own_shift {
            Ok(())
        } else {
            Err(TeamError::Forbidden)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Team {
    members: Vec<Member>,
}

/// Goes over the network as its name; the app puts it into words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum TeamError {
    #[error("{}", tr("Это не похоже на токен. Скопируйте его целиком"))]
    Format,
    #[error("{}", tr("Токен не подходит. Попросите новый у руководителя"))]
    Unknown,
    #[error("{}", tr("Токеном слишком долго не пользовались. Попросите новый"))]
    Expired,
    #[error("{}", tr("Впишите имя"))]
    Name,
    #[error("{}", tr("Ваша роль не позволяет это сделать"))]
    Forbidden,
    #[error("{}", tr("В команде уже максимум участников"))]
    Full,
    #[error("{}", tr("Код не подходит. Возьмите его у того, кто ставил сервер"))]
    Code,
    #[error("{}", tr("Руководитель уже есть. Токен выдаёт он"))]
    HasLead,
}

fn clean_name(name: &str) -> Result<String, TeamError> {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect();
    if name.is_empty() {
        Err(TeamError::Name)
    } else {
        Ok(name)
    }
}

impl Team {
    /// `false` until some lead has signed in: there is nobody to give out tokens.
    pub fn has_lead(&self) -> bool {
        self.members.iter().any(|m| m.role == Role::Lead && m.secret.used)
    }

    /// Adds a lead without asking anyone: the first one, or a way back in for
    /// whoever runs the server. Returns the token.
    pub fn add_lead(
        &mut self,
        name: &str,
        now: DateTime<Utc>,
        fresh: &dyn Fn() -> String,
    ) -> Result<String, TeamError> {
        let name = clean_name(name)?;
        let token = fresh();
        // Leads added this way and never used would only pile up.
        self.members.retain(|m| m.secret.used || !m.secret.by.is_empty());
        self.members.push(Member {
            id: fresh(),
            name,
            role: Role::Lead,
            group: 0,
            secret: Secret::new(&token, "", now),
            joined: None,
            seen: None,
            today: None,
        });
        Ok(token)
    }

    /// Whether `typed` is the code that `code` holds, without telling by the time
    /// taken how much of it is right.
    pub fn code_fits(typed: &str, code: &str) -> bool {
        clean_token(typed).is_ok_and(|typed| digest(&typed) == digest(code.trim()))
    }

    /// Whose token it is.
    fn find(&self, token: &str, now: DateTime<Utc>) -> Result<usize, TeamError> {
        let digest = digest(&clean_token(token)?);
        let at = self
            .members
            .iter()
            .position(|m| m.secret.digest == digest)
            .ok_or(TeamError::Unknown)?;
        if self.members[at].secret.expired(now) {
            return Err(TeamError::Expired);
        }
        Ok(at)
    }

    /// Whether the token opens anything at all.
    pub fn check(&self, token: &str, now: DateTime<Utc>) -> Result<(), TeamError> {
        self.find(token, now).map(|_| ())
    }

    /// Does what the holder of the token asks for, if their role allows it. The
    /// second value tells whether the team has to be saved. `fresh` makes tokens.
    pub fn answer(
        &mut self,
        token: &str,
        request: &Request,
        now: DateTime<Utc>,
        fresh: &dyn Fn() -> String,
    ) -> Result<(Answer, bool), TeamError> {
        let at = self.find(token, now)?;
        let me = &mut self.members[at];
        let first = !me.secret.used;
        me.secret.used = true;
        me.joined.get_or_insert_with(|| moscow(now).date_naive());
        me.seen = Some(now);
        let actor = me.clone();

        let mut given = None;
        let mut save = true;
        match request {
            Request::Hello { tickets } => {
                me.today = Some((moscow(now).date_naive(), (*tickets).min(MAX_COUNT)));
                save = first;
            }
            Request::Rename { name } => me.name = clean_name(name)?,
            Request::Create { name, role, group } => {
                actor.check_place(*role, *group)?;
                let name = clean_name(name)?;
                if self.members.len() >= MAX_MEMBERS {
                    return Err(TeamError::Full);
                }
                let token = fresh();
                self.members.push(Member {
                    id: fresh(),
                    name,
                    role: *role,
                    group: *group,
                    secret: Secret::new(&token, &actor.name, now),
                    joined: None,
                    seen: None,
                    today: None,
                });
                given = Some(token);
            }
            Request::Renew { id } => {
                let token = fresh();
                let member = self.managed(&actor, id)?;
                member.secret = Secret::new(&token, &actor.name, now);
                member.seen = None;
                given = Some(token);
            }
            Request::Edit {
                id,
                name,
                role,
                group,
            } => {
                actor.check_place(*role, *group)?;
                let name = clean_name(name)?;
                let member = self.managed(&actor, id)?;
                (member.name, member.role, member.group) = (name, *role, *group);
            }
            Request::Remove { id } => {
                self.managed(&actor, id)?;
                self.members.retain(|m| m.id != *id);
            }
        }
        // The position may have moved, the digest has not.
        let me = &self.members[self.find(token, now)?];
        let answer = Answer {
            account: self.account(me, now),
            token: given,
            ..Answer::default()
        };
        Ok((answer, save))
    }

    /// A member the actor may change. A stranger's id gets the same refusal.
    fn managed(&mut self, actor: &Member, id: &str) -> Result<&mut Member, TeamError> {
        self.members
            .iter_mut()
            .find(|m| m.id == id && actor.manages(m))
            .ok_or(TeamError::Forbidden)
    }

    /// Name of whoever the member reports to.
    fn manager_of(&self, member: &Member) -> Option<&str> {
        let active = |role: Role, group: Option<usize>| {
            self.members
                .iter()
                .find(|m| m.role == role && m.secret.used && group.is_none_or(|g| m.group == g))
        };
        let manager = match member.role {
            Role::Agent => active(Role::Senior, Some(member.group)).or_else(|| active(Role::Lead, None)),
            Role::Senior => active(Role::Lead, None),
            Role::Lead => None,
        };
        manager.map(|m| m.name.as_str())
    }

    /// The team as this member may see it.
    fn account(&self, me: &Member, now: DateTime<Utc>) -> Account {
        let members = self
            .members
            .iter()
            .filter(|m| me.sees(m))
            .map(|m| {
                let manages = me.manages(m);
                MemberInfo {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    role: m.role,
                    group: m.group,
                    // Ticket counts go up the chain, not sideways.
                    today: (manages || m.id == me.id).then(|| m.tickets(now)),
                    online: m.online(now),
                    waiting: !m.secret.used,
                    expired: m.secret.expired(now),
                    manages,
                    token: manages.then(|| TokenInfo {
                        tail: m.secret.tail.clone(),
                        by: m.secret.by.clone(),
                        at: m.secret.at,
                    }),
                }
            })
            .collect();
        Account {
            id: me.id.clone(),
            name: me.name.clone(),
            role: me.role,
            group: me.group,
            manager: self.manager_of(me).map(str::to_owned),
            joined: me.joined,
            may_give: me.may_give().to_vec(),
            members,
            ..Account::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local!(static NEXT: Cell<u8> = const { Cell::new(0) });

    fn fresh() -> String {
        token_from([NEXT.replace(NEXT.get() + 1); 16])
    }

    fn now() -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000, 0).unwrap()
    }

    fn ask(team: &mut Team, token: &str, request: &Request) -> Result<Answer, TeamError> {
        team.answer(token, request, now(), &fresh)
            .map(|(answer, _)| answer)
    }

    fn hello(team: &mut Team, token: &str) -> Account {
        ask(team, token, &Request::Hello { tickets: 5 }).unwrap().account
    }

    fn create(team: &mut Team, by: &str, name: &str, role: Role, group: usize) -> Result<String, TeamError> {
        let request = Request::Create {
            name: name.into(),
            role,
            group,
        };
        ask(team, by, &request).map(|answer| answer.token.unwrap())
    }

    fn id(team: &Team, name: &str) -> String {
        team.members.iter().find(|m| m.name == name).unwrap().id.clone()
    }

    /// A lead; a senior and two agents in shift A; an agent in B. All have signed in.
    fn team() -> (Team, [String; 5]) {
        let mut team = Team::default();
        let lead = team.add_lead("Lead", now(), &fresh).unwrap();
        let mut add = |name, role, group| create(&mut team, &lead, name, role, group).unwrap();
        let tokens = [
            add("Senior", Role::Senior, 0),
            add("Agent", Role::Agent, 0),
            add("Second", Role::Agent, 0),
            add("Other", Role::Agent, 1),
        ];
        let [senior, agent, second, other] = tokens;
        for token in [&senior, &agent, &second, &other] {
            hello(&mut team, token);
        }
        (team, [lead, senior, agent, second, other])
    }

    #[test]
    fn tokens_are_version_4_uuids() {
        assert_eq!(token_from([0; 16]), "00000000-0000-4000-8000-000000000000");
        assert_eq!(token_from([255; 16]), "ffffffff-ffff-4fff-bfff-ffffffffffff");
        let token = "f29277fc-3837-4e91-8b04-e7e8053bee3d";
        assert_eq!(
            clean_token(" F29277FC-3837-4E91-8B04-E7E8053BEE3D\n"),
            Ok(token.into())
        );
        for wrong in [
            "",
            "boss",
            &token[1..],
            "g29277fc-3837-4e91-8b04-e7e8053bee3d",
            "ы-ы-ы-ы-ы",
        ] {
            assert_eq!(clean_token(wrong), Err(TeamError::Format));
        }
    }

    #[test]
    fn only_a_known_token_opens_and_the_file_does_not_hold_it() {
        let (mut team, [lead, ..]) = team();
        assert!(!serde_json::to_string(&team).unwrap().contains(&lead));
        assert_eq!(
            ask(&mut team, &token_from([200; 16]), &Request::Hello { tickets: 0 }),
            Err(TeamError::Unknown)
        );
        // The digest or an id from the file is not a token.
        let id = id(&team, "Lead");
        assert_eq!(team.check(&id, now()), Err(TeamError::Unknown));
    }

    #[test]
    fn a_lead_makes_leads_and_nobody_else_does() {
        let (mut team, [lead, senior, agent, ..]) = team();
        let second = create(&mut team, &lead, "Second lead", Role::Lead, 0).unwrap();
        assert!(create(&mut team, &second, "Third lead", Role::Lead, 0).is_ok());
        for (by, role, group) in [
            (&senior, Role::Lead, 0),
            (&senior, Role::Senior, 0),
            (&senior, Role::Agent, 1),
            (&agent, Role::Agent, 0),
            (&lead, Role::Agent, 7),
        ] {
            assert_eq!(create(&mut team, by, "X", role, group), Err(TeamError::Forbidden));
        }
        assert!(create(&mut team, &senior, "New", Role::Agent, 0).is_ok());
        // An agent raised by an edit, not only by a new token.
        let edit = |id, role| Request::Edit {
            id,
            name: "A".into(),
            role,
            group: 0,
        };
        let agent_id = id(&team, "Agent");
        assert_eq!(
            ask(&mut team, &senior, &edit(agent_id.clone(), Role::Lead)),
            Err(TeamError::Forbidden)
        );
        ask(&mut team, &lead, &edit(agent_id, Role::Lead)).unwrap();
        assert_eq!(hello(&mut team, &agent).role, Role::Lead);
    }

    #[test]
    fn one_lead_always_remains() {
        let (mut team, [lead, senior, ..]) = team();
        let me = id(&team, "Lead");
        let remove = Request::Remove { id: me };
        assert_eq!(ask(&mut team, &lead, &remove), Err(TeamError::Forbidden));
        assert_eq!(ask(&mut team, &senior, &remove), Err(TeamError::Forbidden));
        let second = create(&mut team, &lead, "Second lead", Role::Lead, 0).unwrap();
        ask(&mut team, &second, &remove).unwrap();
        assert_eq!(team.check(&lead, now()), Err(TeamError::Unknown));
        assert!(team.has_lead());
    }

    #[test]
    fn a_new_token_closes_the_old_one() {
        let (mut team, [_, senior, agent, _, other]) = team();
        let renew = |name: &str, team: &Team| Request::Renew { id: id(team, name) };
        let request = renew("Agent", &team);
        assert_eq!(ask(&mut team, &other, &request), Err(TeamError::Forbidden));
        let new = ask(&mut team, &senior, &request).unwrap().token.unwrap();
        assert_eq!(team.check(&agent, now()), Err(TeamError::Unknown));
        assert_eq!(hello(&mut team, &new).name, "Agent");
        let request = renew("Other", &team);
        assert_eq!(ask(&mut team, &senior, &request), Err(TeamError::Forbidden));
    }

    #[test]
    fn unused_tokens_expire_and_used_ones_do_not() {
        let (mut team, [lead, ..]) = team();
        let unused = create(&mut team, &lead, "Late", Role::Agent, 0).unwrap();
        let later = now() + Duration::days(UNUSED_DAYS + 1);
        assert_eq!(team.check(&unused, later), Err(TeamError::Expired));
        assert_eq!(team.check(&lead, later), Ok(()));
    }

    #[test]
    fn everyone_sees_only_what_their_role_allows() {
        let (mut team, [lead, senior, agent, ..]) = team();
        let view = hello(&mut team, &agent);
        assert_eq!(view.manager.as_deref(), Some("Senior"));
        assert!(
            view.members
                .iter()
                .all(|m| m.name != "Other" && m.token.is_none())
        );
        assert!(view.members.iter().all(|m| m.today.is_none() || m.id == view.id));
        let view = hello(&mut team, &senior);
        assert_eq!(view.members.iter().filter(|m| m.today == Some(5)).count(), 3);
        let view = hello(&mut team, &lead);
        assert_eq!(view.members.len(), 5);
        assert!(view.members.iter().all(|m| m.online));
        // Yesterday's number is not today's, and an hour of silence is offline.
        let tomorrow = now() + Duration::days(1);
        let (answer, save) = team
            .answer(&lead, &Request::Hello { tickets: 1 }, tomorrow, &fresh)
            .unwrap();
        assert!(!save);
        let sum: u32 = answer.account.members.iter().filter_map(|m| m.today).sum();
        assert_eq!(sum, 1);
        assert_eq!(answer.account.members.iter().filter(|m| m.online).count(), 1);
    }

    #[test]
    fn an_unused_first_lead_is_replaced() {
        let mut team = Team::default();
        let first = team.add_lead("Lead", now(), &fresh).unwrap();
        assert!(!team.has_lead());
        let second = team.add_lead("Lead", now(), &fresh).unwrap();
        assert_eq!(team.check(&first, now()), Err(TeamError::Unknown));
        hello(&mut team, &second);
        team.add_lead("Again", now(), &fresh).unwrap();
        assert_eq!(team.members.len(), 2);
    }
}
