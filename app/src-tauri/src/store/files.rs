// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Reading and keeping files that may be large, damaged or edited by hand.

use super::{Error, TriggerSet};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use std::path::Path;
use std::time::Duration;
use std::{fs, io, thread};
use ts_core::i18n::{tr, trf};
use ts_core::{overlay, storage, trigger};

/// Trigger files larger than this are certainly not trigger files.
pub(super) const MAX_TRIGGER_FILE: u64 = 8 * 1024 * 1024;
pub(super) const MAX_JSON_FILE: u64 = 32 * 1024 * 1024;
/// Rewriting a file drops comments and unreadable lines. A version that has any
/// (hand-written or imported) is kept as `.bak`; our own output is not, so the
/// next edit doesn't overwrite that copy.
pub(super) fn keep_hand_edits(path: &Path) -> Result<(), Error> {
    match fs::read_to_string(path) {
        Ok(text) if trigger::serialize(&trigger::parse(&text).triggers) != text => keep_copy(path),
        Err(e) if e.kind() == io::ErrorKind::InvalidData => keep_copy(path),
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Keeps the previous version of a trigger file next to it, as `.bak`.
pub(super) fn keep_copy(path: &Path) -> Result<(), Error> {
    match fs::copy(path, path.with_extension("bak")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

pub(super) fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, Error> {
    if fs::metadata(path)?.len() > limit {
        return Err(Error::Invalid(tr("Файл слишком большой").into()));
    }
    Ok(fs::read(path)?)
}

/// A PNG or JPEG by its content, whatever the name says, of a sensible size.
pub(super) fn read_picture(path: &Path) -> Result<Vec<u8>, Error> {
    let bytes = read_limited(path, overlay::MAX_IMAGE_BYTES)
        .map_err(|_| Error::Invalid(tr("Картинка не читается или больше 5 МБ").into()))?;
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok(bytes)
    } else {
        Err(Error::Invalid(tr("Нужна картинка PNG или JPG").into()))
    }
}

pub(super) fn read_triggers(path: &Path) -> Result<TriggerSet, Error> {
    let bytes = match read_limited(path, MAX_TRIGGER_FILE) {
        Ok(bytes) => bytes,
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => return Ok(TriggerSet::default()),
        Err(e) => return Err(e),
    };
    let parsed = trigger::parse(&String::from_utf8_lossy(&bytes));
    Ok(TriggerSet {
        triggers: parsed.triggers,
        broken_lines: parsed.broken_lines,
    })
}

/// An antivirus or a sync program may hold the file for a moment. Taking that for
/// damage would start the app empty and lose the data with the next save.
fn load_patiently<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T, storage::StorageError> {
    for _ in 0..10 {
        match storage::load(path) {
            Err(storage::StorageError::Io(_)) => thread::sleep(Duration::from_millis(100)),
            other => return other,
        }
    }
    storage::load(path)
}

/// A damaged file must not stop the app, and must not be overwritten either:
/// it is renamed so the user can repair it.
pub(super) fn load_or_set_aside<T: serde::de::DeserializeOwned + Default>(
    path: &Path,
    warnings: &mut Vec<String>,
) -> T {
    load_patiently(path).unwrap_or_else(|error| {
        let aside = path.with_extension("damaged");
        let kept = fs::rename(path, &aside).is_ok();
        let place = if kept { &aside } else { path };
        warnings.push(trf!("Не удалось прочитать {}: {}", place.display(), error));
        T::default()
    })
}

/// The size of every folder under `dir` whose name says it is a cache: `Cache`,
/// `Code Cache`, `GPUCache` and the like. Links are not followed.
pub fn cache_size(dir: &Path) -> u64 {
    fn walk(dir: &Path, cache: bool) -> u64 {
        let Ok(entries) = fs::read_dir(dir) else { return 0 };
        entries
            .flatten()
            .filter_map(|entry| Some((entry.metadata().ok()?, entry)))
            .map(|(data, entry)| {
                if data.is_dir() {
                    let cache = cache || entry.file_name().to_string_lossy().contains("Cache");
                    walk(&entry.path(), cache)
                } else {
                    if cache && data.is_file() { data.len() } else { 0 }
                }
            })
            .sum()
    }
    walk(dir, false)
}

/// Text that only this user of this computer can read back.
pub(super) fn seal(text: &str) -> io::Result<String> {
    #[cfg(windows)]
    let bytes = ts_platform::secret::seal(text.as_bytes())?;
    // Other systems are only for development.
    #[cfg(not(windows))]
    let bytes = text.as_bytes();
    Ok(STANDARD.encode(bytes))
}

pub(super) fn unseal(text: &str) -> io::Result<String> {
    let bytes = STANDARD.decode(text).map_err(io::Error::other)?;
    #[cfg(windows)]
    let bytes = ts_platform::secret::unseal(&bytes)?;
    String::from_utf8(bytes).map_err(io::Error::other)
}
