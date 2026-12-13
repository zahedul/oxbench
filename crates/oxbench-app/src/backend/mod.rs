//! Everything that isn't drawing: each tool's logic (parsing, hashing, diffing…) and the app's
//! services (settings, files, background tasks, update checks, tray and global shortcut).
//! Nothing here draws: services take egui's context only to wake the window when background
//! work finishes.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod bcrypt;
pub mod cached;
pub mod cidr;
pub mod clips;
pub mod clock;
pub mod desktop;
pub mod diff;
pub mod epoch;
pub mod error;
pub mod hash;
pub mod id;
pub mod json;
pub mod jwt;
pub mod keypair;
pub mod lorem;
pub mod markdown;
pub mod password;
pub mod qr;
pub mod random_string;
pub mod save_file;
pub mod settings;
pub mod tasks;
pub mod update_check;
pub mod vault;
pub mod workspace;

pub use error::{CoreError, CoreResult};
