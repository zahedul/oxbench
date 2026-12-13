//! Where the vault file lives and how it is replaced: written owner-only beside the old file,
//! then renamed over it, with the previous version kept as one rolling backup.

use std::path::{Path, PathBuf};

use super::VaultError;
use crate::backend::save_file::{Readers, SaveOutcome, write_file};

pub const VAULT_FILE_NAME: &str = "vault.oxv";

pub struct VaultStore {
    path: PathBuf,
}

impl VaultStore {
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            path: folder.join(VAULT_FILE_NAME),
        }
    }

    fn backup_path(&self) -> PathBuf {
        self.path.with_extension("oxv.bak")
    }

    /// `None` when no vault has been made yet.
    pub fn read(&self) -> Result<Option<Vec<u8>>, VaultError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(VaultError::Storage(format!(
                "The vault file couldn't be read: {error}."
            ))),
        }
    }

    /// Replaces the file. A crash mid-write leaves the old file whole, and the version before
    /// this one is kept as the backup.
    pub fn write(&self, bytes: &[u8]) -> Result<(), VaultError> {
        let storage_error = |what: &str, error: std::io::Error| {
            VaultError::Storage(format!("The vault {what}: {error}."))
        };
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|error| storage_error("folder couldn't be made", error))?;
        }
        let temporary = self.path.with_extension("oxv.tmp");
        if let SaveOutcome::Failed { message } = write_file(&temporary, bytes, Readers::OwnerOnly) {
            return Err(VaultError::Storage(message));
        }
        if self.path.exists() {
            std::fs::rename(&self.path, self.backup_path())
                .map_err(|error| storage_error("backup couldn't be kept", error))?;
        }
        std::fs::rename(&temporary, &self.path)
            .map_err(|error| storage_error("file couldn't be written", error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("oxbench-vault-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn writes_replace_the_file_and_keep_one_backup() {
        let folder = temp_folder("store");
        let store = VaultStore::in_folder(&folder);
        assert_eq!(store.read().unwrap(), None);
        store.write(b"first").unwrap();
        store.write(b"second").unwrap();
        store.write(b"third").unwrap();
        assert_eq!(store.read().unwrap().as_deref(), Some(&b"third"[..]));
        assert_eq!(std::fs::read(store.backup_path()).unwrap(), b"second");
        assert!(!store.path.with_extension("oxv.tmp").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn the_file_is_readable_only_by_its_owner() {
        use std::os::unix::fs::PermissionsExt;
        let folder = temp_folder("mode");
        let store = VaultStore::in_folder(&folder);
        store.write(b"secret").unwrap();
        let mode = std::fs::metadata(&store.path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
