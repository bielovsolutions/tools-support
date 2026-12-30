// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Data the interface receives from the backend, and what the app and the server
//! say to each other.

use crate::team::{Role, TeamError};
use crate::{overlay::Overlay, settings::Settings, tickets::Ledger, trigger::Change};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// Event carrying a fresh [`State`] after anything changed.
pub const STATE_EVENT: &str = "state";
/// `true` while overlays can be dragged.
pub const MOVE_MODE_EVENT: &str = "move-mode";
/// Labels of the overlay windows that should be on screen; any other one fades out.
pub const OVERLAY_EVENT: &str = "overlays-shown";
/// `true` when the quick menu takes input, `false` when only pinned windows show.
pub const MENU_EVENT: &str = "menu-active";
/// A message the user should see, e.g. why a trigger did not fire.
pub const NOTICE_EVENT: &str = "notice";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub settings: Settings,
    pub ledger: Ledger,
    pub overlays: Vec<Overlay>,
    pub triggers: TriggerInfo,
    /// Number of server rules; the rules themselves are loaded by the FAQ page.
    pub rules: usize,
    pub data_dir: String,
    pub version: String,
    /// The app runs as administrator, so it can type into elevated programs.
    pub elevated: bool,
    /// Problems found while reading data files, shown to the user once.
    pub warnings: Vec<String>,
    /// Who is signed in, with everything their role lets them see.
    pub account: Option<Account>,
    pub server: ServerInfo,
    /// There is no server and no lead yet, so nobody could give out a token.
    pub needs_lead: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    /// `None` when the app works on its own.
    pub address: Option<String>,
    /// The last request got an answer.
    pub online: bool,
    /// The server has other base triggers than the ones loaded here.
    pub triggers: bool,
    /// A version newer than this one.
    pub release: Option<String>,
}

/// What the holder of a token asks for; see [`Team::answer`](crate::team::Team::answer).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    /// Signing in, and after that a sign of life every minute.
    Hello {
        tickets: u32,
    },
    Rename {
        name: String,
    },
    /// A new member; the answer carries their token.
    Create {
        name: String,
        role: Role,
        group: usize,
    },
    /// A new token instead of the old one.
    Renew {
        id: String,
    },
    Edit {
        id: String,
        name: String,
        role: Role,
        group: usize,
    },
    Remove {
        id: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub account: Account,
    /// A token just made. It is not kept anywhere, so this is the only time it is seen.
    pub token: Option<String>,
    /// Which base triggers the server has.
    pub triggers: Option<String>,
    /// Which version of the app the server gives out.
    pub release: Option<String>,
}

/// Asks the server for the token of its first lead. Nobody can vouch for them yet,
/// so they show the code that whoever set up the server has got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstLead {
    pub code: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstToken {
    pub token: String,
}

/// The body of a refusal from the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub error: TeamError,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub group: usize,
    /// Name of whoever this person reports to.
    pub manager: Option<String>,
    pub joined: Option<NaiveDate>,
    /// Roles this person may give; empty when they cannot create tokens.
    pub may_give: Vec<Role>,
    pub members: Vec<MemberInfo>,
    /// Name of this computer.
    #[serde(default)]
    pub device: String,
    /// Sign-ins on this computer, newest first.
    #[serde(default)]
    pub sign_ins: Vec<DateTime<Utc>>,
}

/// One row of the team, already filtered by what the signed-in person may see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberInfo {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub group: usize,
    /// Ticket count, only for those above the member.
    pub today: Option<u32>,
    pub online: bool,
    /// Has a token and has not signed in with it yet.
    pub waiting: bool,
    pub expired: bool,
    /// The signed-in person may change or remove this one.
    pub manages: bool,
    /// Only for those who may replace it.
    pub token: Option<TokenInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenInfo {
    pub tail: String,
    /// Name of who gave it; empty for the one made by the server itself.
    pub by: String,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerInfo {
    pub base: usize,
    pub custom: usize,
    pub base_updated: Option<NaiveDate>,
    /// The first changes of the last import, and how many there were of each
    /// kind. The full list can be the whole set, too big to send on every change.
    pub changes: Vec<Change>,
    pub added: usize,
    pub changed: usize,
    pub removed: usize,
    /// Lines of each file that could not be read.
    pub broken_base: Vec<usize>,
    pub broken_custom: Vec<usize>,
}
