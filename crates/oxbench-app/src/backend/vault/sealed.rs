//! The encrypted vault file, `vault.oxv`.
//!
//! A random 256-bit data key encrypts the contents with AES-256-GCM. The data key is stored
//! twice, wrapped by a key derived with Argon2id from the password and again from the recovery
//! key, so either one opens the vault and changing the password re-wraps only 32 bytes.
//!
//! Layout, little-endian:
//!
//! | Bytes | Field |
//! |---|---|
//! | 8 | `MAGIC` |
//! | 1 | format version |
//! | 12 | Argon2id memory (KiB), passes, lanes: three `u32` |
//! | 76 | password slot: salt (16), nonce (12), wrapped data key (48) |
//! | 76 | recovery slot: the same |
//! | 12 | contents nonce |
//! | rest | encrypted contents |
//!
//! Everything before the contents nonce is the header. It is authenticated with the contents,
//! so a changed header is reported as damage rather than read.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::{CryptoRng, RngExt};
use zeroize::Zeroizing;

use super::VaultError;
use super::recovery::RecoveryKey;

const MAGIC: &[u8; 8] = b"OXVAULT\0";
const FORMAT_VERSION: u8 = 1;
const KEY_BYTES: usize = 32;
const SALT_BYTES: usize = 16;
const NONCE_BYTES: usize = 12;
const TAG_BYTES: usize = 16;
const WRAPPED_KEY_BYTES: usize = KEY_BYTES + TAG_BYTES;
const SLOT_BYTES: usize = SALT_BYTES + NONCE_BYTES + WRAPPED_KEY_BYTES;
const PARAMS_BYTES: usize = 12;
const PREFIX_BYTES: usize = MAGIC.len() + 1 + PARAMS_BYTES;
const HEADER_BYTES: usize = PREFIX_BYTES + 2 * SLOT_BYTES;
/// Limits on the cost read from a file, so a damaged or hostile file can't ask for gigabytes.
const MAX_MEMORY_KIB: u32 = 1024 * 1024;
const MAX_PASSES: u32 = 16;
const MAX_LANES: u32 = 8;

/// How hard Argon2id works to turn a password into a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfCost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl KdfCost {
    /// 64 MiB and 3 passes: about half a second on a laptop.
    pub const RECOMMENDED: KdfCost = KdfCost {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };

    fn to_bytes(self) -> [u8; PARAMS_BYTES] {
        let mut bytes = [0; PARAMS_BYTES];
        bytes[0..4].copy_from_slice(&self.memory_kib.to_le_bytes());
        bytes[4..8].copy_from_slice(&self.passes.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.lanes.to_le_bytes());
        bytes
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, VaultError> {
        let number = |at: usize| -> Result<u32, VaultError> {
            let field: [u8; 4] = bytes
                .get(at..at + 4)
                .and_then(|field| field.try_into().ok())
                .ok_or(VaultError::Damaged)?;
            Ok(u32::from_le_bytes(field))
        };
        let cost = KdfCost {
            memory_kib: number(0)?,
            passes: number(4)?,
            lanes: number(8)?,
        };
        let is_in_range = cost.memory_kib <= MAX_MEMORY_KIB
            && (1..=MAX_PASSES).contains(&cost.passes)
            && (1..=MAX_LANES).contains(&cost.lanes);
        if !is_in_range {
            return Err(VaultError::Damaged);
        }
        Ok(cost)
    }

    fn derive_key(
        self,
        secret: &[u8],
        salt: &[u8],
    ) -> Result<Zeroizing<[u8; KEY_BYTES]>, VaultError> {
        let params = Params::new(self.memory_kib, self.passes, self.lanes, Some(KEY_BYTES))
            .map_err(|_| VaultError::Damaged)?;
        let mut key = Zeroizing::new([0; KEY_BYTES]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(secret, salt, key.as_mut())
            .map_err(|error| VaultError::Crypto(error.to_string()))?;
        Ok(key)
    }
}

/// The data key wrapped by one secret: the password or the recovery key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeySlot {
    salt: [u8; SALT_BYTES],
    nonce: [u8; NONCE_BYTES],
    wrapped: [u8; WRAPPED_KEY_BYTES],
}

#[derive(Clone, Copy)]
enum SlotKind {
    Password,
    Recovery,
}

impl SlotKind {
    /// Bound into each wrapped key, so the two slots can't be swapped.
    const fn label(self) -> &'static [u8] {
        match self {
            SlotKind::Password => b"oxbench vault password",
            SlotKind::Recovery => b"oxbench vault recovery",
        }
    }
}

impl KeySlot {
    fn wrap<R: CryptoRng>(
        data_key: &[u8; KEY_BYTES],
        secret: &[u8],
        kind: SlotKind,
        cost: KdfCost,
        rng: &mut R,
    ) -> Result<Self, VaultError> {
        let salt: [u8; SALT_BYTES] = rng.random();
        let nonce: [u8; NONCE_BYTES] = rng.random();
        let wrapping_key = cost.derive_key(secret, &salt)?;
        let wrapped = cipher(&wrapping_key)
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: data_key,
                    aad: &slot_context(kind, cost),
                },
            )
            .map_err(|_| VaultError::Crypto("the key couldn't be wrapped".to_owned()))?;
        let wrapped: [u8; WRAPPED_KEY_BYTES] = wrapped
            .try_into()
            .map_err(|_| VaultError::Crypto("the wrapped key has the wrong size".to_owned()))?;
        Ok(Self {
            salt,
            nonce,
            wrapped,
        })
    }

    /// `None` when `secret` isn't the one this slot was wrapped with.
    fn unwrap(
        &self,
        secret: &[u8],
        kind: SlotKind,
        cost: KdfCost,
    ) -> Result<Option<Zeroizing<[u8; KEY_BYTES]>>, VaultError> {
        let wrapping_key = cost.derive_key(secret, &self.salt)?;
        let Ok(opened) = cipher(&wrapping_key).decrypt(
            &Nonce::from(self.nonce),
            Payload {
                msg: &self.wrapped,
                aad: &slot_context(kind, cost),
            },
        ) else {
            return Ok(None);
        };
        let opened = Zeroizing::new(opened);
        let mut data_key = Zeroizing::new([0; KEY_BYTES]);
        if opened.len() != KEY_BYTES {
            return Err(VaultError::Damaged);
        }
        data_key.copy_from_slice(&opened);
        Ok(Some(data_key))
    }

    fn to_bytes(self) -> [u8; SLOT_BYTES] {
        let mut bytes = [0; SLOT_BYTES];
        bytes[..SALT_BYTES].copy_from_slice(&self.salt);
        bytes[SALT_BYTES..SALT_BYTES + NONCE_BYTES].copy_from_slice(&self.nonce);
        bytes[SALT_BYTES + NONCE_BYTES..].copy_from_slice(&self.wrapped);
        bytes
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, VaultError> {
        let part = |range: std::ops::Range<usize>| bytes.get(range).ok_or(VaultError::Damaged);
        let damaged = |_| VaultError::Damaged;
        Ok(Self {
            salt: part(0..SALT_BYTES)?.try_into().map_err(damaged)?,
            nonce: part(SALT_BYTES..SALT_BYTES + NONCE_BYTES)?
                .try_into()
                .map_err(damaged)?,
            wrapped: part(SALT_BYTES + NONCE_BYTES..SLOT_BYTES)?
                .try_into()
                .map_err(damaged)?,
        })
    }
}

fn cipher(key: &[u8; KEY_BYTES]) -> Aes256Gcm {
    Aes256Gcm::new(&(*key).into())
}

fn slot_context(kind: SlotKind, cost: KdfCost) -> Vec<u8> {
    let mut context = kind.label().to_vec();
    context.push(FORMAT_VERSION);
    context.extend_from_slice(&cost.to_bytes());
    context
}

/// An open vault: its data key, in memory only while unlocked and wiped when dropped.
pub struct UnlockedVault {
    data_key: Zeroizing<[u8; KEY_BYTES]>,
    cost: KdfCost,
    password_slot: KeySlot,
    recovery_slot: KeySlot,
}

/// A new vault and the recovery key to show the user once.
pub struct CreatedVault {
    pub vault: UnlockedVault,
    pub recovery_key: RecoveryKey,
}

/// A vault opened from its file, with the decrypted contents.
pub struct OpenedVault {
    pub vault: UnlockedVault,
    pub contents: Zeroizing<Vec<u8>>,
}

impl UnlockedVault {
    pub fn create<R: CryptoRng>(
        password: &str,
        cost: KdfCost,
        rng: &mut R,
    ) -> Result<CreatedVault, VaultError> {
        check_password(password)?;
        let data_key = Zeroizing::new(rng.random::<[u8; KEY_BYTES]>());
        let recovery_key = RecoveryKey::generate(rng);
        let password_slot = KeySlot::wrap(
            &data_key,
            password.as_bytes(),
            SlotKind::Password,
            cost,
            rng,
        )?;
        let recovery_slot = KeySlot::wrap(
            &data_key,
            recovery_key.secret_bytes(),
            SlotKind::Recovery,
            cost,
            rng,
        )?;
        Ok(CreatedVault {
            vault: Self {
                data_key,
                cost,
                password_slot,
                recovery_slot,
            },
            recovery_key,
        })
    }

    pub fn unlock(file: &[u8], password: &str) -> Result<OpenedVault, VaultError> {
        Self::open(file, password.as_bytes(), SlotKind::Password)
    }

    pub fn unlock_with_recovery_key(
        file: &[u8],
        recovery_key: &RecoveryKey,
    ) -> Result<OpenedVault, VaultError> {
        Self::open(file, recovery_key.secret_bytes(), SlotKind::Recovery)
    }

    fn open(file: &[u8], secret: &[u8], kind: SlotKind) -> Result<OpenedVault, VaultError> {
        let header = read_header(file)?;
        let slot = match kind {
            SlotKind::Password => header.password_slot,
            SlotKind::Recovery => header.recovery_slot,
        };
        let data_key = slot.unwrap(secret, kind, header.cost)?.ok_or(match kind {
            SlotKind::Password => VaultError::WrongPassword,
            SlotKind::Recovery => VaultError::WrongRecoveryKey,
        })?;
        let (header_bytes, rest) = file.split_at(HEADER_BYTES);
        let (nonce, sealed) = rest.split_at(NONCE_BYTES);
        let nonce: [u8; NONCE_BYTES] = nonce.try_into().map_err(|_| VaultError::Damaged)?;
        let contents = cipher(&data_key)
            .decrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: sealed,
                    aad: header_bytes,
                },
            )
            .map_err(|_| VaultError::Damaged)?;
        Ok(OpenedVault {
            vault: Self {
                data_key,
                cost: header.cost,
                password_slot: header.password_slot,
                recovery_slot: header.recovery_slot,
            },
            contents: Zeroizing::new(contents),
        })
    }

    /// The whole file for `contents`, encrypted with a fresh nonce.
    pub fn seal<R: CryptoRng>(&self, contents: &[u8], rng: &mut R) -> Result<Vec<u8>, VaultError> {
        let mut file = Vec::with_capacity(HEADER_BYTES + NONCE_BYTES + contents.len() + TAG_BYTES);
        file.extend_from_slice(MAGIC);
        file.push(FORMAT_VERSION);
        file.extend_from_slice(&self.cost.to_bytes());
        file.extend_from_slice(&self.password_slot.to_bytes());
        file.extend_from_slice(&self.recovery_slot.to_bytes());
        let nonce: [u8; NONCE_BYTES] = rng.random();
        let sealed = cipher(&self.data_key)
            .encrypt(
                &Nonce::from(nonce),
                Payload {
                    msg: contents,
                    aad: &file,
                },
            )
            .map_err(|_| VaultError::Crypto("the vault couldn't be encrypted".to_owned()))?;
        file.extend_from_slice(&nonce);
        file.extend_from_slice(&sealed);
        Ok(file)
    }

    /// Takes effect in the file at the next `seal`. Asking for the current password first is
    /// the caller's job.
    pub fn change_password<R: CryptoRng>(
        &mut self,
        new_password: &str,
        rng: &mut R,
    ) -> Result<(), VaultError> {
        check_password(new_password)?;
        self.password_slot = KeySlot::wrap(
            &self.data_key,
            new_password.as_bytes(),
            SlotKind::Password,
            self.cost,
            rng,
        )?;
        Ok(())
    }

    /// A new recovery key; the old one stops working at the next `seal`.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the vault settings (issue #8) will offer it")
    )]
    pub fn replace_recovery_key<R: CryptoRng>(
        &mut self,
        rng: &mut R,
    ) -> Result<RecoveryKey, VaultError> {
        let recovery_key = RecoveryKey::generate(rng);
        self.recovery_slot = KeySlot::wrap(
            &self.data_key,
            recovery_key.secret_bytes(),
            SlotKind::Recovery,
            self.cost,
            rng,
        )?;
        Ok(recovery_key)
    }
}

fn check_password(password: &str) -> Result<(), VaultError> {
    if password.is_empty() {
        return Err(VaultError::EmptyPassword);
    }
    Ok(())
}

struct Header {
    cost: KdfCost,
    password_slot: KeySlot,
    recovery_slot: KeySlot,
}

fn read_header(file: &[u8]) -> Result<Header, VaultError> {
    if !file.starts_with(MAGIC) {
        return Err(VaultError::NotAVault);
    }
    let version = *file.get(MAGIC.len()).ok_or(VaultError::Damaged)?;
    if version > FORMAT_VERSION {
        return Err(VaultError::NewerFormat(version));
    }
    if version != FORMAT_VERSION || file.len() < HEADER_BYTES + NONCE_BYTES + TAG_BYTES {
        return Err(VaultError::Damaged);
    }
    let params_at = MAGIC.len() + 1;
    Ok(Header {
        cost: KdfCost::from_bytes(&file[params_at..PREFIX_BYTES])?,
        password_slot: KeySlot::from_bytes(&file[PREFIX_BYTES..PREFIX_BYTES + SLOT_BYTES])?,
        recovery_slot: KeySlot::from_bytes(&file[PREFIX_BYTES + SLOT_BYTES..HEADER_BYTES])?,
    })
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    /// Cheap enough for tests; the format records the cost, so it reads back the same way.
    const TEST_COST: KdfCost = KdfCost {
        memory_kib: 64,
        passes: 1,
        lanes: 1,
    };
    const SECRET_TEXT: &[u8] = b"db password: hunter2";

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    fn new_vault_file(password: &str) -> (Vec<u8>, RecoveryKey) {
        let mut rng = rng();
        let created = UnlockedVault::create(password, TEST_COST, &mut rng).unwrap();
        let file = created.vault.seal(SECRET_TEXT, &mut rng).unwrap();
        (file, created.recovery_key)
    }

    #[test]
    fn contents_round_trip_and_never_appear_in_the_file() {
        let (file, _) = new_vault_file("correct horse");
        assert!(
            !file
                .windows(SECRET_TEXT.len())
                .any(|window| window == SECRET_TEXT)
        );
        assert!(!file.windows(13).any(|window| window == b"correct horse"));
        let opened = UnlockedVault::unlock(&file, "correct horse").unwrap();
        assert_eq!(opened.contents.as_slice(), SECRET_TEXT);
    }

    #[test]
    fn a_wrong_password_or_recovery_key_is_refused() {
        let (file, _) = new_vault_file("correct horse");
        assert_eq!(
            UnlockedVault::unlock(&file, "wrong horse").err(),
            Some(VaultError::WrongPassword)
        );
        let other_key = RecoveryKey::generate(&mut StdRng::seed_from_u64(1));
        assert_eq!(
            UnlockedVault::unlock_with_recovery_key(&file, &other_key).err(),
            Some(VaultError::WrongRecoveryKey)
        );
    }

    #[test]
    fn the_recovery_key_resets_a_forgotten_password() {
        let (file, recovery_key) = new_vault_file("forgotten");
        let typed = recovery_key.words().collect::<Vec<_>>().join(" ");
        let mut opened =
            UnlockedVault::unlock_with_recovery_key(&file, &RecoveryKey::parse(&typed).unwrap())
                .unwrap();
        opened.vault.change_password("new one", &mut rng()).unwrap();
        let file = opened.vault.seal(&opened.contents, &mut rng()).unwrap();
        assert_eq!(
            UnlockedVault::unlock(&file, "new one")
                .unwrap()
                .contents
                .as_slice(),
            SECRET_TEXT
        );
        assert_eq!(
            UnlockedVault::unlock(&file, "forgotten").err(),
            Some(VaultError::WrongPassword)
        );
    }

    #[test]
    fn a_new_recovery_key_retires_the_old_one() {
        let (file, old_key) = new_vault_file("pw");
        let mut opened = UnlockedVault::unlock(&file, "pw").unwrap();
        let new_key = opened.vault.replace_recovery_key(&mut rng()).unwrap();
        let file = opened.vault.seal(&opened.contents, &mut rng()).unwrap();
        assert!(UnlockedVault::unlock_with_recovery_key(&file, &new_key).is_ok());
        assert_eq!(
            UnlockedVault::unlock_with_recovery_key(&file, &old_key).err(),
            Some(VaultError::WrongRecoveryKey)
        );
    }

    #[test]
    fn damaged_or_foreign_files_are_reported() {
        let (file, _) = new_vault_file("pw");
        let mut flipped = file.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 1;
        assert_eq!(
            UnlockedVault::unlock(&flipped, "pw").err(),
            Some(VaultError::Damaged)
        );
        let mut changed_header = file.clone();
        changed_header[HEADER_BYTES - 1] ^= 1;
        assert!(UnlockedVault::unlock(&changed_header, "pw").is_err());
        assert_eq!(
            UnlockedVault::unlock(&file[..40], "pw").err(),
            Some(VaultError::Damaged)
        );
        assert_eq!(
            UnlockedVault::unlock(b"{\"clips\": []}", "pw").err(),
            Some(VaultError::NotAVault)
        );
        let mut newer = file;
        newer[MAGIC.len()] = FORMAT_VERSION + 1;
        assert_eq!(
            UnlockedVault::unlock(&newer, "pw").err(),
            Some(VaultError::NewerFormat(FORMAT_VERSION + 1))
        );
    }

    #[test]
    fn a_file_asking_for_huge_memory_is_refused() {
        let (mut file, _) = new_vault_file("pw");
        let params_at = MAGIC.len() + 1;
        file[params_at..params_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            UnlockedVault::unlock(&file, "pw").err(),
            Some(VaultError::Damaged)
        );
    }

    #[test]
    fn an_empty_password_is_refused() {
        assert_eq!(
            UnlockedVault::create("", TEST_COST, &mut rng()).err(),
            Some(VaultError::EmptyPassword)
        );
    }
}
