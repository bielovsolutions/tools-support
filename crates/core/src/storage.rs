// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! JSON files on disk. Writes are atomic, so a crash never leaves a half-written file.

use crate::i18n::trf;
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, io, path::Path};

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("{}", trf!("файл повреждён: {}", .0))]
    Format(#[from] serde_json::Error),
}

/// Returns the default value when the file does not exist yet. A damaged file is
/// an error: silently replacing it would destroy the user's data.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> Result<T, StorageError> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // The full name is kept: `a.json` must not touch the user's own `a.tmp`.
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let mut file = fs::File::create(&temporary)?;
    io::Write::write_all(&mut file, bytes)?;
    file.sync_all()?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_is_default_damaged_is_an_error_and_save_replaces() {
        let dir = std::env::temp_dir().join(format!("ts-storage-{}", std::process::id()));
        let path = dir.join("data.json");
        assert_eq!(load::<Vec<u8>>(&path).unwrap(), Vec::<u8>::new());
        save(&path, &vec![1u8, 2]).unwrap();
        save(&path, &vec![3u8]).unwrap();
        assert_eq!(load::<Vec<u8>>(&path).unwrap(), vec![3]);
        fs::write(&path, "{").unwrap();
        assert!(load::<Vec<u8>>(&path).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_neighbour_with_the_same_stem_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("ts-storage-tmp-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("report.tmp"), "mine").unwrap();
        save(&dir.join("report.json"), &1u8).unwrap();
        assert_eq!(fs::read_to_string(dir.join("report.tmp")).unwrap(), "mine");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }
}
