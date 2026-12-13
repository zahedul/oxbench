//! The Vault: logins, keys and secrets kept in one encrypted file that only the user's password
//! (or recovery key) opens. `sealed` is the file format and encryption, `recovery` the recovery
//! key, and `store` how the file is written to disk.

pub mod entries;
pub mod recovery;
pub mod sealed;
pub mod store;

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VaultError {
    #[error("That password doesn't open this vault.")]
    WrongPassword,
    #[error("That recovery key doesn't open this vault.")]
    WrongRecoveryKey,
    #[error("{0}")]
    RecoveryKeyFormat(String),
    #[error("The vault password can't be empty.")]
    EmptyPassword,
    #[error("This file isn't an Oxbench vault.")]
    NotAVault,
    #[error("This vault was saved by a newer Oxbench (format {0}). Update Oxbench to open it.")]
    NewerFormat(u8),
    #[error("The vault file is damaged, so it can't be opened. It hasn't been changed.")]
    Damaged,
    #[error("Encryption failed: {0}.")]
    Crypto(String),
    #[error("{0}")]
    Storage(String),
}
