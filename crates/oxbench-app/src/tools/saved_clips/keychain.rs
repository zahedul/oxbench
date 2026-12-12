//! The system credential store: Keychain on macOS, Credential Manager on Windows, Secret
//! Service on Linux. It holds only the key that encrypts the clips file.

use std::path::PathBuf;

use super::file_vault::{FileVault, KEY_BYTES, KeySource};
use crate::APP_NAME;

const SERVICE: &str = "Oxbench Saved Clips";
const KEY_ACCOUNT: &str = "encryption-key";
const FILE_NAME: &str = "saved-clips.vault";

pub type SystemVault = FileVault<KeyringKey>;

pub fn open_system_vault() -> SystemVault {
    FileVault::new(vault_path(), KeyringKey)
}

/// Beside the app's settings, such as `~/Library/Application Support/Oxbench` on macOS.
fn vault_path() -> PathBuf {
    eframe::storage_dir(APP_NAME)
        .unwrap_or_else(std::env::temp_dir)
        .join(FILE_NAME)
}

/// The encryption key, stored as bytes under one keychain entry.
pub struct KeyringKey;

impl KeySource for KeyringKey {
    /// The first launch makes a random key; every later one reads it back.
    fn load_or_create_key(&self) -> Result<[u8; KEY_BYTES], String> {
        let entry = keyring::Entry::new(SERVICE, KEY_ACCOUNT)
            .map_err(|error| describe_store_error(&error))?;
        match entry.get_secret() {
            Ok(stored) => stored.try_into().map_err(|_| {
                "The saved clips key in the system keychain has the wrong length.".to_owned()
            }),
            Err(keyring::Error::NoEntry) => {
                let key: [u8; KEY_BYTES] = rand::random();
                entry
                    .set_secret(&key)
                    .map_err(|error| describe_store_error(&error))?;
                Ok(key)
            }
            Err(error) => Err(describe_store_error(&error)),
        }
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
