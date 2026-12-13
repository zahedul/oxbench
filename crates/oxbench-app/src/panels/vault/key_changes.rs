//! What the vault settings do: change the master password, replace the recovery key, export a
//! backup and switch auto-lock. Key changes are made in memory first and written only once
//! they are complete, so a wrong password or a cancelled step leaves the file as it was.

use std::time::Instant;

use eframe::egui;

use super::settings::{PendingKeys, SettingsAction, minutes_text};
use super::{KeyJob, Screen, VaultTool, save_session};
use crate::backend::save_file::{Readers, SaveOutcome, save_with_dialog};
use crate::backend::vault::recovery::RecoveryKey;
use crate::backend::vault::sealed::UnlockedVault;
use crate::components::status::StatusTone;

/// The result of a key change, made on the background thread.
pub struct ChangedKeys {
    vault: UnlockedVault,
    recovery_key: Option<RecoveryKey>,
    is_password_changed: bool,
}

/// What to change once the current password has opened the file.
struct KeyChange {
    current: String,
    new_password: Option<String>,
    should_replace_recovery_key: bool,
}

impl VaultTool {
    pub(super) fn handle_settings_action(&mut self, action: SettingsAction, ctx: &egui::Context) {
        match action {
            SettingsAction::Back => self.close_settings(None),
            SettingsAction::ChangePassword {
                current,
                new,
                should_replace_recovery_key,
            } => self.start_key_change(
                ctx,
                KeyChange {
                    current,
                    new_password: Some(new),
                    should_replace_recovery_key,
                },
            ),
            SettingsAction::ReplaceRecoveryKey { password } => self.start_key_change(
                ctx,
                KeyChange {
                    current: password,
                    new_password: None,
                    should_replace_recovery_key: true,
                },
            ),
            SettingsAction::KeepNewKeys => self.keep_new_keys(),
            SettingsAction::DiscardNewKeys => self.close_settings(Some((
                StatusTone::Neutral,
                "Nothing changed. Your password and recovery key are as they were.".to_owned(),
            ))),
            SettingsAction::SavedKeyFile(outcome) => self.report_saved_file(outcome),
            SettingsAction::ExportBackup => self.export_backup(),
            SettingsAction::SetAutoLock(is_on) => self.set_auto_lock(is_on),
            SettingsAction::SetAutoLockMinutes(minutes) => self.set_auto_lock_minutes(minutes),
        }
    }

    fn close_settings(&mut self, notice: Option<(StatusTone, String)>) {
        if let Screen::Unlocked(session) = &mut self.screen {
            session.settings = None;
        }
        self.notice = notice;
    }

    /// Checks the current password against the file, not the open vault, so a wrong guess
    /// can't change anything.
    fn start_key_change(&mut self, ctx: &egui::Context, change: KeyChange) {
        let file = match self.store.read() {
            Ok(Some(file)) => file,
            Ok(None) => {
                self.notice = Some((
                    StatusTone::Error,
                    "The vault file is missing, so nothing can be changed.".to_owned(),
                ));
                return;
            }
            Err(error) => {
                self.notice = Some((StatusTone::Error, error.to_string()));
                return;
            }
        };
        self.notice = None;
        self.job.start(ctx, move || {
            let changed = UnlockedVault::unlock(&file, &change.current).and_then(|opened| {
                let mut vault = opened.vault;
                let mut rng = rand::rng();
                if let Some(password) = &change.new_password {
                    vault.change_password(password, &mut rng)?;
                }
                let recovery_key = if change.should_replace_recovery_key {
                    Some(vault.replace_recovery_key(&mut rng)?)
                } else {
                    None
                };
                Ok(ChangedKeys {
                    vault,
                    recovery_key,
                    is_password_changed: change.new_password.is_some(),
                })
            });
            KeyJob::KeysChanged(changed)
        });
    }

    /// Writes a password-only change at once; a new recovery key waits until it is saved.
    pub(super) fn finish_key_change(&mut self, changed: ChangedKeys) {
        let Screen::Unlocked(session) = &mut self.screen else {
            return;
        };
        let Some(page) = &mut session.settings else {
            return;
        };
        match changed.recovery_key {
            Some(recovery_key) => {
                page.pending = Some(Box::new(PendingKeys::new(
                    changed.vault,
                    recovery_key,
                    changed.is_password_changed,
                )));
            }
            None => self.apply_keys(changed.vault, changed.is_password_changed, false),
        }
    }

    fn keep_new_keys(&mut self) {
        let Screen::Unlocked(session) = &mut self.screen else {
            return;
        };
        let Some(pending) = session
            .settings
            .as_mut()
            .and_then(|page| page.pending.take())
        else {
            return;
        };
        let PendingKeys {
            vault,
            is_password_changed,
            ..
        } = *pending;
        self.apply_keys(vault, is_password_changed, true);
    }

    fn apply_keys(
        &mut self,
        vault: UnlockedVault,
        is_password_changed: bool,
        is_key_replaced: bool,
    ) {
        let Screen::Unlocked(session) = &mut self.screen else {
            return;
        };
        let previous = std::mem::replace(&mut session.vault, vault);
        if let Err(error) = save_session(&self.store, session) {
            session.vault = previous;
            self.notice = Some((StatusTone::Error, error));
            return;
        }
        let message = match (is_password_changed, is_key_replaced) {
            (true, true) => {
                "Password and recovery key changed. The old ones no longer open the vault."
            }
            (true, false) => {
                "Password changed. Use the new one from now on; your recovery key still works."
            }
            _ => "New recovery key in place. The old one no longer opens the vault.",
        };
        self.close_settings(Some((StatusTone::Success, message.to_owned())));
    }

    fn report_saved_file(&mut self, outcome: SaveOutcome) {
        self.notice = Some(match outcome {
            SaveOutcome::Saved { file_name } => (
                StatusTone::Success,
                format!("Saved {file_name}. Move it somewhere safe, then delete this copy."),
            ),
            SaveOutcome::Failed { message } => (StatusTone::Error, message),
        });
    }

    /// The vault file as it is on disk: still encrypted, so the copy needs the password too.
    fn export_backup(&mut self) {
        let file = match self.store.read() {
            Ok(Some(file)) => file,
            Ok(None) => {
                self.notice = Some((
                    StatusTone::Error,
                    "There is no vault file to export yet.".to_owned(),
                ));
                return;
            }
            Err(error) => {
                self.notice = Some((StatusTone::Error, error.to_string()));
                return;
            }
        };
        let name = format!(
            "oxbench-vault-{}.oxv",
            chrono::Local::now().format("%Y-%m-%d")
        );
        let outcome = save_with_dialog(
            "Export encrypted backup",
            &name,
            Some(("Oxbench vault", &["oxv"])),
            &file,
            Readers::OwnerOnly,
        );
        self.notice = match outcome {
            Some(SaveOutcome::Saved { file_name }) => Some((
                StatusTone::Success,
                format!("Exported {file_name}. It opens with today's password or recovery key."),
            )),
            Some(SaveOutcome::Failed { message }) => Some((StatusTone::Error, message)),
            None => None,
        };
    }

    fn set_auto_lock(&mut self, is_on: bool) {
        let Screen::Unlocked(session) = &mut self.screen else {
            return;
        };
        session.contents.settings.should_auto_lock = is_on;
        let message = if is_on {
            "Auto-lock is on."
        } else {
            "Auto-lock is off. Lock the vault yourself when you step away."
        };
        self.notice = Some(match save_session(&self.store, session) {
            Ok(()) => (StatusTone::Success, message.to_owned()),
            Err(error) => (StatusTone::Error, error),
        });
        self.last_activity = Instant::now();
    }

    fn set_auto_lock_minutes(&mut self, minutes: u32) {
        let Screen::Unlocked(session) = &mut self.screen else {
            return;
        };
        session.contents.settings.auto_lock_minutes = minutes;
        let message = format!(
            "The vault now locks after {} without use.",
            minutes_text(minutes)
        );
        self.notice = Some(match save_session(&self.store, session) {
            Ok(()) => (StatusTone::Success, message),
            Err(error) => (StatusTone::Error, error),
        });
        self.last_activity = Instant::now();
    }
}
