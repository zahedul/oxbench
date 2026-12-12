//! The recovery key: 24 words from the EFF large word list (about 310 bits), shown once when the
//! vault is made. It opens the vault like the password does, so a forgotten password can be reset.

use rand::CryptoRng;
use rand::seq::IndexedRandom;
use zeroize::Zeroizing;

use super::VaultError;

pub const RECOVERY_WORD_COUNT: usize = 24;

/// The words, lower case and separated by single spaces. Wiped from memory when dropped.
pub struct RecoveryKey(Zeroizing<String>);

impl RecoveryKey {
    pub fn generate<R: CryptoRng>(rng: &mut R) -> Self {
        let words: Vec<&str> = (0..RECOVERY_WORD_COUNT)
            .filter_map(|_| eff_wordlist::large::LIST.choose(rng))
            .map(|(_, word)| *word)
            .collect();
        Self(Zeroizing::new(words.join(" ")))
    }

    /// Reads a key as typed or pasted: any case, any spacing or line breaks.
    pub fn parse(typed: &str) -> Result<Self, VaultError> {
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        if words.len() != RECOVERY_WORD_COUNT {
            return Err(VaultError::RecoveryKeyFormat(format!(
                "A recovery key has {RECOVERY_WORD_COUNT} words; this has {}.",
                words.len()
            )));
        }
        if let Some(unknown) = words.iter().find(|word| !is_recovery_word(word)) {
            return Err(VaultError::RecoveryKeyFormat(format!(
                "\"{unknown}\" isn't one of the recovery key's words. Check its spelling."
            )));
        }
        Ok(Self(Zeroizing::new(words.join(" "))))
    }

    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.0.split(' ')
    }

    pub(super) fn secret_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

fn is_recovery_word(word: &str) -> bool {
    eff_wordlist::large::LIST
        .iter()
        .any(|(_, listed)| *listed == word)
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    #[test]
    fn a_new_key_has_twenty_four_listed_words() {
        let key = RecoveryKey::generate(&mut StdRng::seed_from_u64(7));
        let words: Vec<&str> = key.words().collect();
        assert_eq!(words.len(), RECOVERY_WORD_COUNT);
        assert!(words.iter().all(|word| is_recovery_word(word)));
    }

    #[test]
    fn typed_keys_are_read_in_any_case_and_spacing() {
        let key = RecoveryKey::generate(&mut StdRng::seed_from_u64(7));
        let typed = key.words().collect::<Vec<_>>().join("\n  ").to_uppercase();
        let parsed = RecoveryKey::parse(&typed).unwrap();
        assert_eq!(parsed.secret_bytes(), key.secret_bytes());
    }

    #[test]
    fn short_or_misspelt_keys_are_explained() {
        let error = RecoveryKey::parse("abacus abdomen").err().unwrap();
        assert_eq!(
            error.to_string(),
            "A recovery key has 24 words; this has 2."
        );
        let typed = ["abacus"; 23].join(" ") + " zzzz";
        let error = RecoveryKey::parse(&typed).err().unwrap();
        assert!(error.to_string().contains("\"zzzz\" isn't one of"));
    }
}
