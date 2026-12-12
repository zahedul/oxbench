//! How an earlier version kept clips: one credential-store entry per clip, plus one listing
//! their ids. Only read now, to move those clips into the encrypted file (see `migrate`).
//!
//! Windows caps an entry at 2,560 bytes, less than a large private key, so a value longer than
//! `PART_BYTES` is split across numbered part entries. Its own entry then holds only a marker
//! with the part count. Values that fit are stored whole, as clips saved before parts existed.

use serde::{Deserialize, Serialize};

use super::migrate::LegacyVault;
use super::vault::{Clip, ClipVault};

const INDEX_ACCOUNT: &str = "index";
const CLIP_ACCOUNT_PREFIX: &str = "clip-";
/// Under Windows' 2,560-byte cap, leaving room for the store's own encoding.
const PART_BYTES: usize = 2048;
/// JSON starts with `{` or `[`, so a stored value can never begin with this.
const PARTS_MARKER: &str = "oxbench-parts:";

/// Byte values kept under an account name, as a credential store holds them.
pub trait SecretStore: Send {
    fn read(&self, account: &str) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, account: &str, value: &[u8]) -> Result<(), String>;
    /// Removing an account that holds nothing is not an error.
    fn remove(&self, account: &str) -> Result<(), String>;
}

pub struct EntryVault<S: SecretStore> {
    store: S,
    /// Ids in the order they were saved, as the index entry holds them.
    ids: Vec<String>,
}

impl<S: SecretStore> EntryVault<S> {
    pub fn new(store: S) -> Self {
        Self {
            store,
            ids: Vec::new(),
        }
    }

    fn read_json<T: for<'de> Deserialize<'de>>(&self, account: &str) -> Result<Option<T>, String> {
        let Some(bytes) = self.read_value(account)? else {
            return Ok(None);
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|error| format!("A saved clip couldn't be read: {error}"))
    }

    fn write_json<T: Serialize>(&self, account: &str, value: &T) -> Result<(), String> {
        let json = serde_json::to_vec(value)
            .map_err(|error| format!("A clip couldn't be prepared for saving: {error}"))?;
        self.write_value(account, &json)
    }

    fn read_value(&self, account: &str) -> Result<Option<Vec<u8>>, String> {
        let Some(stored) = self.store.read(account)? else {
            return Ok(None);
        };
        let Some(count) = parse_part_count(&stored) else {
            return Ok(Some(stored));
        };
        let mut value = Vec::with_capacity(count * PART_BYTES);
        for index in 0..count {
            let part = self
                .store
                .read(&part_account(account, index))?
                .ok_or_else(|| {
                    "A saved clip is missing a piece and couldn't be read.".to_owned()
                })?;
            value.extend_from_slice(&part);
        }
        Ok(Some(value))
    }

    /// Parts are written before the marker, so the marker never names a part that isn't there.
    fn write_value(&self, account: &str, value: &[u8]) -> Result<(), String> {
        let old_count = self.stored_part_count(account)?;
        if value.len() <= PART_BYTES {
            self.store.write(account, value)?;
            return self.remove_parts(account, 0..old_count);
        }
        let parts: Vec<&[u8]> = value.chunks(PART_BYTES).collect();
        for (index, part) in parts.iter().enumerate() {
            self.store.write(&part_account(account, index), part)?;
        }
        let marker = format!("{PARTS_MARKER}{}", parts.len());
        self.store.write(account, marker.as_bytes())?;
        self.remove_parts(account, parts.len()..old_count)
    }

    fn remove_value(&self, account: &str) -> Result<(), String> {
        let old_count = self.stored_part_count(account)?;
        self.store.remove(account)?;
        self.remove_parts(account, 0..old_count)
    }

    fn stored_part_count(&self, account: &str) -> Result<usize, String> {
        let stored = self.store.read(account)?;
        Ok(stored.as_deref().and_then(parse_part_count).unwrap_or(0))
    }

    fn remove_parts(&self, account: &str, indexes: std::ops::Range<usize>) -> Result<(), String> {
        for index in indexes {
            self.store.remove(&part_account(account, index))?;
        }
        Ok(())
    }

    fn write_index(&self) -> Result<(), String> {
        self.write_json(INDEX_ACCOUNT, &self.ids)
    }
}

impl<S: SecretStore> ClipVault for EntryVault<S> {
    fn load(&mut self) -> Result<Vec<Clip>, String> {
        self.ids = self.read_json(INDEX_ACCOUNT)?.unwrap_or_default();
        let mut clips = Vec::with_capacity(self.ids.len());
        for id in &self.ids {
            // An entry deleted outside Oxbench just drops out of the list.
            if let Some(clip) = self.read_json::<Clip>(&clip_account(id))? {
                clips.push(clip);
            }
        }
        Ok(clips)
    }

    fn put(&mut self, clip: &Clip) -> Result<(), String> {
        self.write_json(&clip_account(&clip.id), clip)?;
        if self.ids.contains(&clip.id) {
            return Ok(());
        }
        self.ids.push(clip.id.clone());
        self.write_index()
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        self.remove_value(&clip_account(id))?;
        self.ids.retain(|saved| saved != id);
        self.write_index()
    }
}

impl<S: SecretStore> LegacyVault for EntryVault<S> {
    /// Removes every clip and then the index, so a later load finds nothing to move.
    fn remove_all(&mut self) -> Result<(), String> {
        for id in &self.ids {
            self.remove_value(&clip_account(id))?;
        }
        self.ids.clear();
        self.remove_value(INDEX_ACCOUNT)
    }
}

fn clip_account(id: &str) -> String {
    format!("{CLIP_ACCOUNT_PREFIX}{id}")
}

fn part_account(account: &str, index: usize) -> String {
    format!("{account}#part{index}")
}

fn parse_part_count(stored: &[u8]) -> Option<usize> {
    std::str::from_utf8(stored)
        .ok()?
        .strip_prefix(PARTS_MARKER)?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use super::*;

    /// A credential store in a map, refusing values over Windows' limit as the real one does.
    #[derive(Default)]
    struct MapStore {
        entries: Mutex<BTreeMap<String, Vec<u8>>>,
    }

    const WINDOWS_LIMIT: usize = 2560;

    impl SecretStore for MapStore {
        fn read(&self, account: &str) -> Result<Option<Vec<u8>>, String> {
            Ok(self.entries.lock().unwrap().get(account).cloned())
        }

        fn write(&self, account: &str, value: &[u8]) -> Result<(), String> {
            if value.len() > WINDOWS_LIMIT {
                return Err(format!("{account} is too long"));
            }
            self.entries
                .lock()
                .unwrap()
                .insert(account.to_owned(), value.to_vec());
            Ok(())
        }

        fn remove(&self, account: &str) -> Result<(), String> {
            self.entries.lock().unwrap().remove(account);
            Ok(())
        }
    }

    fn clip(id: &str, text: &str) -> Clip {
        Clip {
            id: id.to_owned(),
            label: format!("Clip {id}"),
            text: text.to_owned(),
            is_secret: true,
            saved_at: 1_700_000_000,
        }
    }

    fn accounts(vault: &EntryVault<MapStore>) -> Vec<String> {
        vault
            .store
            .entries
            .lock()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    }

    fn reopen(vault: EntryVault<MapStore>) -> EntryVault<MapStore> {
        EntryVault::new(vault.store)
    }

    #[test]
    fn small_clips_are_one_entry_each() {
        let mut vault = EntryVault::new(MapStore::default());
        vault.put(&clip("a", "hunter2")).unwrap();
        vault.put(&clip("b", "https://example.com")).unwrap();
        assert_eq!(accounts(&vault), ["clip-a", "clip-b", "index"]);
        let mut vault = reopen(vault);
        let texts: Vec<String> = vault.load().unwrap().into_iter().map(|c| c.text).collect();
        assert_eq!(texts, ["hunter2", "https://example.com"]);
    }

    #[test]
    fn a_long_clip_is_split_into_parts_and_read_back_whole() {
        let key = "MIIJQgIBADANBgkqhkiG9w0BAQEFAASC".repeat(200);
        let mut vault = EntryVault::new(MapStore::default());
        vault.put(&clip("a", &key)).unwrap();
        assert!(accounts(&vault).contains(&"clip-a#part3".to_owned()));
        let mut vault = reopen(vault);
        assert_eq!(vault.load().unwrap()[0].text, key);
    }

    #[test]
    fn shrinking_or_deleting_a_clip_removes_its_parts() {
        let mut vault = EntryVault::new(MapStore::default());
        vault.put(&clip("a", &"x".repeat(9000))).unwrap();
        vault.put(&clip("a", "short now")).unwrap();
        assert_eq!(accounts(&vault), ["clip-a", "index"]);
        vault.put(&clip("b", &"y".repeat(9000))).unwrap();
        vault.delete("b").unwrap();
        assert_eq!(accounts(&vault), ["clip-a", "index"]);
        assert_eq!(reopen(vault).load().unwrap()[0].text, "short now");
    }

    #[test]
    fn hundreds_of_clips_fit_in_the_index() {
        let mut vault = EntryVault::new(MapStore::default());
        for number in 0..300 {
            vault
                .put(&clip(&format!("0190a5d2ac96-{number:08x}"), "note"))
                .unwrap();
        }
        assert_eq!(reopen(vault).load().unwrap().len(), 300);
    }

    #[test]
    fn removing_all_leaves_no_entries() {
        let mut vault = EntryVault::new(MapStore::default());
        vault.put(&clip("a", &"x".repeat(9000))).unwrap();
        vault.put(&clip("b", "short")).unwrap();
        vault.remove_all().unwrap();
        assert_eq!(accounts(&vault), Vec::<String>::new());
        assert_eq!(reopen(vault).load().unwrap(), []);
    }

    #[test]
    fn a_missing_part_is_reported() {
        let mut vault = EntryVault::new(MapStore::default());
        vault.put(&clip("a", &"x".repeat(9000))).unwrap();
        vault.store.remove("clip-a#part1").unwrap();
        let error = reopen(vault).load().unwrap_err();
        assert!(error.contains("missing a piece"), "{error}");
    }
}
