//! Keeps every clip in one JSON file that only the user's account can read. Clips aren't
//! encrypted: secrets that need that belong in the Vault.

use std::path::{Path, PathBuf};

use super::vault::{Clip, ClipVault};
use crate::backend::save_file::{Readers, SaveOutcome, write_file};

#[cfg(not(test))]
const FILE_NAME: &str = "saved-clips.json";

/// Beside the app's settings, such as `~/Library/Application Support/Oxbench` on macOS.
#[cfg(not(test))]
pub fn open_clip_file() -> ClipFile {
    let folder = eframe::storage_dir(crate::APP_NAME).unwrap_or_else(std::env::temp_dir);
    ClipFile::new(folder.join(FILE_NAME))
}

pub struct ClipFile {
    path: PathBuf,
    clips: Vec<Clip>,
    /// False until the file has been read, and when it exists but couldn't be: saving then
    /// would overwrite it.
    is_safe_to_save: bool,
}

impl ClipFile {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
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
        let json = serde_json::to_vec_pretty(&self.clips)
            .map_err(|error| format!("Clips couldn't be prepared for saving: {error}"))?;
        write_replacing(&self.path, &json)
    }
}

impl ClipVault for ClipFile {
    fn load(&mut self) -> Result<Vec<Clip>, String> {
        self.clips = match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
                format!("The saved clips file isn't one Oxbench can read: {error}")
            })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(format!("Saved clips couldn't be opened: {error}")),
        };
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

    fn clip(id: &str, text: &str) -> Clip {
        Clip {
            id: id.to_owned(),
            label: format!("Clip {id}"),
            text: text.to_owned(),
            is_secret: true,
            saved_at: 1_700_000_000,
        }
    }

    fn temporary_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "oxbench-clip-file-{name}-{}",
            rand::random::<u32>()
        ));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn clips_survive_a_reopen_in_an_owner_only_file() {
        let folder = temporary_folder("reopen");
        let path = folder.join("clips.json");
        let mut clips = ClipFile::new(path.clone());
        assert_eq!(clips.load().unwrap(), []);
        clips.put(&clip("a", "first")).unwrap();
        clips.put(&clip("b", &"long ".repeat(2000))).unwrap();
        clips.delete("b").unwrap();
        let texts: Vec<String> = ClipFile::new(path.clone())
            .load()
            .unwrap()
            .into_iter()
            .map(|clip| clip.text)
            .collect();
        assert_eq!(texts, ["first"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_damaged_file_is_reported_and_left_alone() {
        let folder = temporary_folder("damaged");
        let path = folder.join("clips.json");
        std::fs::write(&path, b"not json").unwrap();
        let mut clips = ClipFile::new(path.clone());
        let error = clips.load().unwrap_err();
        assert!(error.contains("isn't one Oxbench can read"), "{error}");
        assert!(clips.put(&clip("a", "new")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"not json");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn nothing_is_saved_before_the_file_is_read() {
        let folder = temporary_folder("unread");
        let path = folder.join("clips.json");
        std::fs::write(&path, b"[]").unwrap();
        assert!(ClipFile::new(path.clone()).put(&clip("a", "new")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"[]");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
