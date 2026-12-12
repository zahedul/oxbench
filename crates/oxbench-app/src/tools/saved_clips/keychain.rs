//! The system credential store: Keychain on macOS, Credential Manager on Windows, Secret
//! Service on Linux. It holds the key that encrypts the clips file, and the entries an earlier
//! version stored clips in until they are moved.

use std::path::PathBuf;

use super::entry_vault::{EntryVault, SecretStore};
use super::file_vault::{FileVault, KEY_BYTES, KeySource};
use super::migrate::MigratingVault;
use crate::APP_NAME;

const SERVICE: &str = "Oxbench Saved Clips";
const KEY_ACCOUNT: &str = "encryption-key";
const FILE_NAME: &str = "saved-clips.vault";

pub type SystemVault = MigratingVault<FileVault<KeyringStore>, EntryVault<KeyringStore>>;

pub fn open_system_vault() -> SystemVault {
    MigratingVault::new(
        FileVault::new(vault_path(), KeyringStore),
        EntryVault::new(KeyringStore),
    )
}

/// Beside the app's settings, such as `~/Library/Application Support/Oxbench` on macOS.
fn vault_path() -> PathBuf {
    eframe::storage_dir(APP_NAME)
        .unwrap_or_else(std::env::temp_dir)
        .join(FILE_NAME)
}

/// Values are stored as bytes, not text: Windows stores text as UTF-16, halving what fits.
pub struct KeyringStore;

impl KeyringStore {
    fn entry(account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, account).map_err(|error| describe_store_error(&error))
    }
}

impl SecretStore for KeyringStore {
    fn read(&self, account: &str) -> Result<Option<Vec<u8>>, String> {
        match Self::entry(account)?.get_secret() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(describe_store_error(&error)),
        }
    }

    fn write(&self, account: &str, value: &[u8]) -> Result<(), String> {
        Self::entry(account)?
            .set_secret(value)
            .map_err(|error| describe_store_error(&error))
    }

    fn remove(&self, account: &str) -> Result<(), String> {
        match Self::entry(account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(describe_store_error(&error)),
        }
    }
}

impl KeySource for KeyringStore {
    /// The first launch makes a random key; every later one reads it back.
    fn load_or_create_key(&self) -> Result<[u8; KEY_BYTES], String> {
        if let Some(stored) = self.read(KEY_ACCOUNT)? {
            return stored.try_into().map_err(|_| {
                "The saved clips key in the system keychain has the wrong length.".to_owned()
            });
        }
        let key: [u8; KEY_BYTES] = rand::random();
        self.write(KEY_ACCOUNT, &key)?;
        Ok(key)
    }
}

fn describe_store_error(error: &keyring::Error) -> String {
    match error {
        keyring::Error::NoDefaultStore | keyring::Error::NoStorageAccess(_) => format!(
            "The system keychain isn't available, so clips can't be kept after you quit: {error}"
        ),
        keyring::Error::PlatformFailure(_) if error.to_string().contains("-128") => {
            "macOS asked for permission to use the keychain and it was refused. Reopen Saved \
             Clips and choose Always Allow."
                .to_owned()
        }
        _ => format!("The system keychain refused: {error}"),
    }
}
