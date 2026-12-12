//! Moves clips from the store an earlier version used into the current one, once.
//!
//! The old entries are removed only after every clip is safely in the new store. If anything
//! fails, such as a refused keychain prompt, they stay put and the move is tried again at the
//! next launch, so nothing is lost.

use super::vault::{Clip, ClipVault};

/// A store whose contents can all be removed at once.
pub trait LegacyVault: ClipVault {
    fn remove_all(&mut self) -> Result<(), String>;
}

pub struct MigratingVault<C: ClipVault, L: LegacyVault> {
    current: C,
    legacy: L,
    warning: Option<String>,
}

impl<C: ClipVault, L: LegacyVault> MigratingVault<C, L> {
    pub fn new(current: C, legacy: L) -> Self {
        Self {
            current,
            legacy,
            warning: None,
        }
    }

    fn move_legacy_clips(&mut self, clips: &mut Vec<Clip>) -> Result<(), String> {
        let old = self.legacy.load()?;
        if old.is_empty() {
            return Ok(());
        }
        for clip in old {
            if clips.iter().any(|saved| saved.id == clip.id) {
                continue;
            }
            self.current.put(&clip)?;
            clips.push(clip);
        }
        self.legacy.remove_all()
    }
}

impl<C: ClipVault, L: LegacyVault> ClipVault for MigratingVault<C, L> {
    fn load(&mut self) -> Result<Vec<Clip>, String> {
        let mut clips = self.current.load()?;
        if let Err(message) = self.move_legacy_clips(&mut clips) {
            self.warning = Some(format!(
                "Clips saved by an earlier version couldn't be moved yet, so they're kept where \
                 they are and tried again next time: {message}"
            ));
        }
        Ok(clips)
    }

    fn put(&mut self, clip: &Clip) -> Result<(), String> {
        self.current.put(clip)
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        self.current.delete(id)
    }

    fn take_warning(&mut self) -> Option<String> {
        self.warning.take()
    }
}

#[cfg(test)]
mod tests {
    use super::super::vault::MemoryVault;
    use super::*;

    /// A legacy store that can be told to refuse reads, as a denied keychain prompt does.
    #[derive(Default)]
    struct OldStore {
        clips: MemoryVault,
        is_refusing: bool,
    }

    impl ClipVault for OldStore {
        fn load(&mut self) -> Result<Vec<Clip>, String> {
            if self.is_refusing {
                return Err("User canceled the operation.".to_owned());
            }
            self.clips.load()
        }

        fn put(&mut self, clip: &Clip) -> Result<(), String> {
            self.clips.put(clip)
        }

        fn delete(&mut self, id: &str) -> Result<(), String> {
            self.clips.delete(id)
        }
    }

    impl LegacyVault for OldStore {
        fn remove_all(&mut self) -> Result<(), String> {
            self.clips.clips.lock().unwrap().clear();
            Ok(())
        }
    }

    fn clip(id: &str) -> Clip {
        Clip {
            id: id.to_owned(),
            label: id.to_owned(),
            text: format!("text {id}"),
            is_secret: false,
            saved_at: 1_700_000_000,
        }
    }

    fn old_store_with(ids: &[&str]) -> OldStore {
        let store = OldStore::default();
        for id in ids {
            store.clips.clips.lock().unwrap().push(clip(id));
        }
        store
    }

    #[test]
    fn old_clips_move_over_once_and_the_old_store_is_emptied() {
        let current = MemoryVault::default();
        current.clips.lock().unwrap().push(clip("new"));
        let mut vault = MigratingVault::new(current.clone(), old_store_with(&["a", "b"]));
        let ids: Vec<String> = vault.load().unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, ["new", "a", "b"]);
        assert_eq!(current.stored().len(), 3);
        assert_eq!(vault.legacy.clips.stored(), []);
        assert_eq!(vault.take_warning(), None);
        assert_eq!(vault.load().unwrap().len(), 3);
    }

    #[test]
    fn a_refused_read_keeps_the_old_clips_and_warns() {
        let current = MemoryVault::default();
        let mut old = old_store_with(&["a"]);
        old.is_refusing = true;
        let mut vault = MigratingVault::new(current.clone(), old);
        assert_eq!(vault.load().unwrap(), []);
        let warning = vault.take_warning().unwrap();
        assert!(warning.contains("tried again next time"), "{warning}");
        assert_eq!(vault.legacy.clips.stored().len(), 1);

        vault.legacy.is_refusing = false;
        assert_eq!(vault.load().unwrap().len(), 1);
        assert_eq!(vault.legacy.clips.stored(), []);
    }
}
