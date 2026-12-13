//! The recovery key: 24 characters in six groups of four (`K7QM-2VXP-…`), shown once when the
//! vault is made. It opens the vault like the password does, so a forgotten password can be reset.
//!
//! The alphabet has 32 symbols, so the key holds 120 random bits: far beyond guessing, and the
//! recovery slot is still behind Argon2id. It leaves out 0, 1, I and O, which are easy to misread.

use rand::{CryptoRng, RngExt};
use zeroize::Zeroizing;

use super::VaultError;

pub const RECOVERY_KEY_LENGTH: usize = 24;
pub const RECOVERY_GROUP_LENGTH: usize = 4;
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// The 24 characters, upper case with no separators. Wiped from memory when dropped.
pub struct RecoveryKey(Zeroizing<String>);

impl RecoveryKey {
    pub fn generate<R: CryptoRng>(rng: &mut R) -> Self {
        let key: String = (0..RECOVERY_KEY_LENGTH)
            .map(|_| char::from(ALPHABET[rng.random_range(0..ALPHABET.len())]))
            .collect();
        Self(Zeroizing::new(key))
    }

    /// Reads a key as typed or pasted: any case, with or without spaces and dashes.
    pub fn parse(typed: &str) -> Result<Self, VaultError> {
        let key: String = typed
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if let Some(unknown) = key.chars().find(|c| !is_recovery_character(*c)) {
            return Err(VaultError::RecoveryKeyFormat(format!(
                "\"{unknown}\" isn't used in recovery keys. They have no 0, 1, I or O; check \
                 for a misread letter."
            )));
        }
        let length = key.chars().count();
        if length != RECOVERY_KEY_LENGTH {
            return Err(VaultError::RecoveryKeyFormat(format!(
                "A recovery key has {RECOVERY_KEY_LENGTH} characters; this has {length}."
            )));
        }
        Ok(Self(Zeroizing::new(key)))
    }

    /// The six groups of four, as shown to the user.
    pub fn groups(&self) -> impl Iterator<Item = &str> {
        (0..RECOVERY_KEY_LENGTH / RECOVERY_GROUP_LENGTH).map(|group| {
            let start = group * RECOVERY_GROUP_LENGTH;
            &self.0[start..start + RECOVERY_GROUP_LENGTH]
        })
    }

    /// `K7QM-2VXP-…`, for copying and saving.
    pub fn grouped(&self) -> Zeroizing<String> {
        Zeroizing::new(self.groups().collect::<Vec<_>>().join("-"))
    }

    /// The last group, which the user types back to show the key was saved.
    pub fn last_group(&self) -> &str {
        &self.0[RECOVERY_KEY_LENGTH - RECOVERY_GROUP_LENGTH..]
    }

    pub(super) fn secret_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

fn is_recovery_character(c: char) -> bool {
    u8::try_from(c).is_ok_and(|byte| ALPHABET.contains(&byte))
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    #[test]
    fn a_new_key_has_six_groups_from_the_alphabet() {
        let key = RecoveryKey::generate(&mut StdRng::seed_from_u64(7));
        let groups: Vec<&str> = key.groups().collect();
        assert_eq!(groups.len(), 6);
        assert!(
            groups
                .iter()
                .all(|group| group.len() == RECOVERY_GROUP_LENGTH)
        );
        assert!(
            key.grouped()
                .chars()
                .all(|c| c == '-' || is_recovery_character(c))
        );
        assert_eq!(key.last_group(), groups[5]);
    }

    #[test]
    fn typed_keys_are_read_in_any_case_and_spacing() {
        let key = RecoveryKey::generate(&mut StdRng::seed_from_u64(7));
        let typed = key
            .groups()
            .collect::<Vec<_>>()
            .join(" - \n")
            .to_lowercase();
        let parsed = RecoveryKey::parse(&typed).unwrap();
        assert_eq!(parsed.secret_bytes(), key.secret_bytes());
    }

    #[test]
    fn short_or_mistyped_keys_are_explained() {
        let error = RecoveryKey::parse("K7QM-2VXP").err().unwrap();
        assert_eq!(
            error.to_string(),
            "A recovery key has 24 characters; this has 8."
        );
        let error = RecoveryKey::parse("K7QM-2VXP-9LDA-4HTR-8WNE-C3Z0")
            .err()
            .unwrap();
        assert!(error.to_string().contains("\"0\" isn't used"));
    }
}
