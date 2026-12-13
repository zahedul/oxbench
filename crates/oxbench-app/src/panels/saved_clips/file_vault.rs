//! Keeps every clip in one file, encrypted with AES-256-GCM under a key held in the system
//! credential store. Reading the store once per launch means macOS asks for permission once,
//! not once per clip, and no store's size limit applies to the clips.
//!
//! File layout: `MAGIC`, then a fresh 12-byte nonce, then the encrypted JSON list of clips.

use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};

use super::vault::{Clip, ClipVault};
use crate::backend::save_file::{Readers, SaveOutcome, write_file};

pub const KEY_BYTES: usize = 32;
const NONCE_BYTES: usize = 12;
const MAGIC: &[u8] = b"OXCLIPS1";

/// Where the encryption key comes from: the credential store, or a fixed key in tests.
pub trait KeySource: Send {
    fn load_or_create_key(&self) -> Result<[u8; KEY_BYTES], String>;
}

pub struct FileVault<K: KeySource> {
    path: PathBuf,
    keys: K,
    cipher: Option<Aes256Gcm>,
    clips: Vec<Clip>,
    /// False when the file exists but couldn't be read: saving then would overwrite it.
    is_safe_to_save: bool,
}

impl<K: KeySource> FileVault<K> {
    pub fn new(path: PathBuf, keys: K) -> Self {
        Self {
            path,
            keys,
            cipher: None,
            clips: Vec::new(),
            is_safe_to_save: false,
        }
    }

    fn save(&self) -> Result<(), String> {
        if !self.is_safe_to_save {
            return Err(
                "Saved clips couldn't be read, so changes aren't saved over them.".to_owned(),
            );
        }
        let Some(cipher) = &self.cipher else {
            return Err("Saved clips weren't opened before saving.".to_owned());
        };
        let json = serde_json::to_vec(&self.clips)
            .map_err(|error| format!("Clips couldn't be prepared for saving: {error}"))?;
        let nonce_bytes: [u8; NONCE_BYTES] = rand::random();
        let sealed = cipher
            .encrypt(&Nonce::from(nonce_bytes), json.as_slice())
            .map_err(|_| "Clips couldn't be encrypted.".to_owned())?;
        let mut bytes = Vec::with_capacity(MAGIC.len() + NONCE_BYTES + sealed.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&nonce_bytes);
        bytes.extend_from_slice(&sealed);
        write_replacing(&self.path, &bytes)
    }
}

impl<K: KeySource> ClipVault for FileVault<K> {
    fn load(&mut self) -> Result<Vec<Clip>, String> {
        let key = self.keys.load_or_create_key()?;
        let cipher = Aes256Gcm::new(&key.into());
        self.clips = match std::fs::read(&self.path) {
            Ok(bytes) => open_sealed(&cipher, &bytes)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(format!("Saved clips couldn't be opened: {error}")),
        };
        self.cipher = Some(cipher);
        self.is_safe_to_save = true;
        Ok(self.clips.clone())
    }

    fn put(&mut self, clip: &Clip) -> Result<(), String> {
        match self.clips.iter_mut().find(|saved| saved.id == clip.id) {
            Some(saved) => clip.clone_into(saved),
            None => self.clips.push(clip.clone()),
        }
        self.save()
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        self.clips.retain(|saved| saved.id != id);
        self.save()
    }
}

fn open_sealed(cipher: &Aes256Gcm, bytes: &[u8]) -> Result<Vec<Clip>, String> {
    let unreadable = || "The saved clips file isn't one Oxbench can read.".to_owned();
    let rest = bytes.strip_prefix(MAGIC).ok_or_else(unreadable)?;
    if rest.len() < NONCE_BYTES {
        return Err(unreadable());
    }
    let (nonce_bytes, sealed) = rest.split_at(NONCE_BYTES);
    let nonce_bytes: [u8; NONCE_BYTES] = nonce_bytes.try_into().map_err(|_| unreadable())?;
    let json = cipher
        .decrypt(&Nonce::from(nonce_bytes), sealed)
        .map_err(|_| {
            "Saved clips couldn't be decrypted: the key in the system keychain doesn't match them."
                .to_owned()
        })?;
    serde_json::from_slice(&json).map_err(|error| format!("Saved clips couldn't be read: {error}"))
}

/// Writes beside the file, then renames over it, so a crash mid-write never leaves half a file.
fn write_replacing(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("The folder for saved clips couldn't be made: {error}"))?;
    }
    let temporary = path.with_extension("tmp");
    if let SaveOutcome::Failed { message } = write_file(&temporary, bytes, Readers::OwnerOnly) {
        return Err(message);
    }
    std::fs::rename(&temporary, path)
        .map_err(|error| format!("Saved clips couldn't be written: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedKey([u8; KEY_BYTES]);

    impl KeySource for FixedKey {
        fn load_or_create_key(&self) -> Result<[u8; KEY_BYTES], String> {
            Ok(self.0)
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

    fn vault_in(folder: &Path, key: u8) -> FileVault<FixedKey> {
        FileVault::new(folder.join("clips.vault"), FixedKey([key; KEY_BYTES]))
    }

    fn temporary_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "oxbench-file-vault-{name}-{}",
            rand::random::<u32>()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn clips_survive_a_reopen_and_never_appear_in_plain_text() {
        let folder = temporary_folder("reopen");
        let mut vault = vault_in(&folder, 7);
        assert_eq!(vault.load().unwrap(), []);
        vault.put(&clip("a", "hunter2-correct-horse")).unwrap();
        vault.put(&clip("b", &"long ".repeat(2000))).unwrap();
        vault.delete("b").unwrap();
        let bytes = std::fs::read(folder.join("clips.vault")).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("hunter2"));
        let texts: Vec<String> = vault_in(&folder, 7)
            .load()
            .unwrap()
            .into_iter()
            .map(|clip| clip.text)
            .collect();
        assert_eq!(texts, ["hunter2-correct-horse"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(folder.join("clips.vault"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_wrong_key_is_reported_and_the_file_is_left_alone() {
        let folder = temporary_folder("wrong-key");
        let mut vault = vault_in(&folder, 1);
        vault.load().unwrap();
        vault.put(&clip("a", "secret")).unwrap();
        let before = std::fs::read(folder.join("clips.vault")).unwrap();

        let mut other = vault_in(&folder, 2);
        let error = other.load().unwrap_err();
        assert!(error.contains("doesn't match"), "{error}");
        assert!(other.put(&clip("b", "new")).is_err());
        assert_eq!(std::fs::read(folder.join("clips.vault")).unwrap(), before);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_is_reported() {
        let folder = temporary_folder("damaged");
        std::fs::write(folder.join("clips.vault"), b"not a vault").unwrap();
        let error = vault_in(&folder, 1).load().unwrap_err();
        assert!(error.contains("isn't one Oxbench can read"), "{error}");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
