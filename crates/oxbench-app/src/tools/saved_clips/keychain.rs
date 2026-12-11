//! The system credential store: Keychain on macOS, Credential Manager on Windows, Secret
//! Service on Linux.
//!
//! Each clip is its own entry, with one more entry listing their ids. Windows caps an entry at
//! 2,560 bytes, which one entry for every clip would soon pass.

use serde::{Deserialize, Serialize};

use super::vault::{Clip, ClipVault};

const SERVICE: &str = "Oxbench Saved Clips";
const INDEX_ACCOUNT: &str = "index";
const CLIP_ACCOUNT_PREFIX: &str = "clip-";

/// The platform's credential store.
#[derive(Default)]
pub struct SystemVault {
    /// Ids in the order they were saved, as the index entry holds them.
    ids: Vec<String>,
}

impl SystemVault {
    fn entry(account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, account).map_err(|error| describe_store_error(&error))
    }

    fn read_json<T: for<'de> Deserialize<'de>>(account: &str) -> Result<Option<T>, String> {
        match Self::entry(account)?.get_password() {
            Ok(json) => serde_json::from_str(&json)
                .map(Some)
                .map_err(|error| format!("A saved clip couldn't be read: {error}")),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(describe_store_error(&error)),
        }
    }

    fn write_json<T: Serialize>(account: &str, value: &T) -> Result<(), String> {
        let json = serde_json::to_string(value)
            .map_err(|error| format!("A clip couldn't be prepared for saving: {error}"))?;
        Self::entry(account)?
            .set_password(&json)
            .map_err(|error| describe_store_error(&error))
    }

    fn write_index(&self) -> Result<(), String> {
        Self::write_json(INDEX_ACCOUNT, &self.ids)
    }
}

impl ClipVault for SystemVault {
    fn load(&mut self) -> Result<Vec<Clip>, String> {
        self.ids = Self::read_json(INDEX_ACCOUNT)?.unwrap_or_default();
        let mut clips = Vec::with_capacity(self.ids.len());
        for id in &self.ids {
            // An entry deleted outside Oxbench just drops out of the list.
            if let Some(clip) = Self::read_json::<Clip>(&clip_account(id))? {
                clips.push(clip);
            }
        }
        Ok(clips)
    }

    fn put(&mut self, clip: &Clip) -> Result<(), String> {
        Self::write_json(&clip_account(&clip.id), clip)?;
        if self.ids.contains(&clip.id) {
            return Ok(());
        }
        self.ids.push(clip.id.clone());
        self.write_index()
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        match Self::entry(&clip_account(id))?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(describe_store_error(&error)),
        }
        self.ids.retain(|saved| saved != id);
        self.write_index()
    }
}

fn clip_account(id: &str) -> String {
    format!("{CLIP_ACCOUNT_PREFIX}{id}")
}

fn describe_store_error(error: &keyring::Error) -> String {
    match error {
        keyring::Error::NoDefaultStore | keyring::Error::NoStorageAccess(_) => format!(
            "The system keychain isn't available, so clips can't be kept after you quit: {error}"
        ),
        keyring::Error::TooLong(..) => {
            "This clip is too long for the system keychain to hold.".to_owned()
        }
        _ => format!("The system keychain refused: {error}"),
    }
}
