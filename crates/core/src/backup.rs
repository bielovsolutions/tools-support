// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! One file with the parts of the app the user chose to move to another PC.

use crate::i18n::tr;
use crate::{overlay::Overlay, rules::RuleBook, settings::Hotkeys, settings::Settings, tickets::Ledger};
use serde::{Deserialize, Serialize};

pub const FORMAT: u32 = 1;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Backup {
    pub format: u32,
    pub settings: Option<Settings>,
    pub hotkeys: Option<Hotkeys>,
    /// Contents of the custom trigger file.
    pub triggers: Option<String>,
    /// Pictures are not included: overlays keep their file names only.
    pub overlays: Option<Vec<Overlay>>,
    pub tickets: Option<Ledger>,
    pub rules: Option<RuleBook>,
}

/// What a backup file holds, shown before anything is imported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Info {
    pub file: String,
    pub size: u64,
    pub parts: Parts,
}

impl Backup {
    pub fn parts(&self) -> Parts {
        Parts {
            settings: self.settings.is_some(),
            hotkeys: self.hotkeys.is_some(),
            triggers: self.triggers.is_some(),
            overlays: self.overlays.is_some(),
            tickets: self.tickets.is_some(),
            rules: self.rules.is_some(),
        }
    }
}

/// Which parts to export or import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parts {
    pub settings: bool,
    pub hotkeys: bool,
    pub triggers: bool,
    pub overlays: bool,
    pub tickets: bool,
    pub rules: bool,
}

impl Parts {
    pub const ALL: Self = Self {
        settings: true,
        hotkeys: true,
        triggers: true,
        overlays: true,
        tickets: true,
        rules: true,
    };
}

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("{}", tr("Это не файл резервной копии Tools Support"))]
    Unreadable(#[from] serde_json::Error),
    #[error("{}", tr("Копия сделана в более новой версии приложения"))]
    TooNew,
}

pub fn read(bytes: &[u8]) -> Result<Backup, BackupError> {
    let mut backup: Backup = serde_json::from_slice(bytes)?;
    if backup.format > FORMAT {
        return Err(BackupError::TooNew);
    }
    if let Some(overlays) = &mut backup.overlays {
        crate::overlay::sanitize_all(overlays);
    }
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_foreign_and_newer_files() {
        assert!(matches!(read(b"{}"), Err(BackupError::Unreadable(_))));
        assert!(matches!(read(br#"{"format":99}"#), Err(BackupError::TooNew)));
        assert!(read(br#"{"format":1}"#).is_ok());
    }
}
