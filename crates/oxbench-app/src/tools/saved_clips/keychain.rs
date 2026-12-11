//! The system credential store: Keychain on macOS, Credential Manager on Windows, Secret
//! Service on Linux.

use super::entry_vault::{EntryVault, SecretStore};

const SERVICE: &str = "Oxbench Saved Clips";

pub fn open_system_vault() -> EntryVault<KeyringStore> {
    EntryVault::new(KeyringStore)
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

fn describe_store_error(error: &keyring::Error) -> String {
    match error {
        keyring::Error::NoDefaultStore | keyring::Error::NoStorageAccess(_) => format!(
            "The system keychain isn't available, so clips can't be kept after you quit: {error}"
        ),
        _ => format!("The system keychain refused: {error}"),
    }
}
