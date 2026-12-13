//! Vault: logins, API keys, SSH keys and other secrets in one encrypted file, opened with the
//! user's password or recovery key. Key derivation is slow on purpose, so it runs on a
//! background thread; everything else happens on the UI thread.

mod browser;
mod clipboard;
mod detail;
mod editor;
mod lock_screens;

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use eframe::egui;

use crate::APP_NAME;
use crate::backend::tasks::JobSlot;
use crate::backend::vault::VaultError;
use crate::backend::vault::entries::VaultContents;
use crate::backend::vault::recovery::RecoveryKey;
use crate::backend::vault::sealed::{CreatedVault, KdfCost, OpenedVault, UnlockedVault};
use crate::backend::vault::store::VaultStore;
use crate::components::status::StatusTone;
use crate::panels::tool::Tool;
use browser::Browser;
use lock_screens::{ResetForm, SetupForm, UnlockForm};

const AUTO_LOCK_AFTER: Duration = Duration::from_mins(5);
const LOCK_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::L);

/// What the background thread hands back after deriving a key.
enum KeyJob {
    Created(Result<CreatedVault, VaultError>),
    Opened(Result<OpenedVault, VaultError>),
}

/// The open vault: its key, what it holds, and how it is being browsed.
pub struct Session {
    vault: UnlockedVault,
    contents: VaultContents,
    browser: Browser,
}

enum Screen {
    Setup(SetupForm),
    /// Shown once, right after the vault is made.
    RecoveryKey {
        session: Box<Session>,
        key: RecoveryKey,
        has_saved_it: bool,
    },
    Locked(UnlockForm),
    Reset(ResetForm),
    Unlocked(Box<Session>),
}

pub struct VaultTool {
    store: VaultStore,
    cost: KdfCost,
    idle_limit: Duration,
    screen: Screen,
    job: JobSlot<KeyJob>,
    last_activity: Instant,
    notice: Option<(StatusTone, String)>,
}

/// Where the vault file lives. Tests use a folder of their own, never the real one.
pub fn vault_folder() -> std::path::PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("oxbench-test-vault-{}", std::process::id()));
    }
    eframe::storage_dir(APP_NAME).unwrap_or_else(std::env::temp_dir)
}

impl Default for VaultTool {
    fn default() -> Self {
        let folder = vault_folder();
        Self::new(
            VaultStore::in_folder(&folder),
            KdfCost::RECOMMENDED,
            AUTO_LOCK_AFTER,
        )
    }
}

impl VaultTool {
    pub fn new(store: VaultStore, cost: KdfCost, idle_limit: Duration) -> Self {
        let (screen, notice) = match store.read() {
            Ok(None) => (Screen::Setup(SetupForm::default()), None),
            Ok(Some(_)) => (Screen::Locked(UnlockForm::default()), None),
            Err(error) => (
                Screen::Locked(UnlockForm::default()),
                Some((StatusTone::Error, error.to_string())),
            ),
        };
        Self {
            store,
            cost,
            idle_limit,
            screen,
            job: JobSlot::default(),
            last_activity: Instant::now(),
            notice,
        }
    }

    fn is_working(&self) -> bool {
        self.job.is_running()
    }

    fn start_create(&mut self, ctx: &egui::Context, password: String) {
        let cost = self.cost;
        self.notice = None;
        self.job.start(ctx, move || {
            KeyJob::Created(UnlockedVault::create(&password, cost, &mut rand::rng()))
        });
    }

    fn start_unlock(&mut self, ctx: &egui::Context, password: String) {
        let file = match self.store.read() {
            Ok(Some(file)) => file,
            Ok(None) => {
                self.screen = Screen::Setup(SetupForm::default());
                return;
            }
            Err(error) => {
                self.notice = Some((StatusTone::Error, error.to_string()));
                return;
            }
        };
        self.notice = None;
        self.job.start(ctx, move || {
            KeyJob::Opened(UnlockedVault::unlock(&file, &password))
        });
    }

    fn start_reset(&mut self, ctx: &egui::Context, recovery_key: RecoveryKey, password: String) {
        let Ok(Some(file)) = self.store.read() else {
            self.notice = Some((
                StatusTone::Error,
                "There is no vault file to reset.".to_owned(),
            ));
            return;
        };
        self.notice = None;
        self.job.start(ctx, move || {
            let opened = UnlockedVault::unlock_with_recovery_key(&file, &recovery_key).and_then(
                |mut opened| {
                    opened.vault.change_password(&password, &mut rand::rng())?;
                    Ok(opened)
                },
            );
            KeyJob::Opened(opened)
        });
    }

    /// Picks up a finished key job and moves to the screen it leads to.
    fn finish_job(&mut self) {
        self.job.poll();
        if matches!(self.job, JobSlot::Lost) {
            self.job = JobSlot::default();
            self.notice = Some((
                StatusTone::Error,
                "The vault couldn't be opened: the worker stopped.".to_owned(),
            ));
            return;
        }
        let JobSlot::Finished(_) = &self.job else {
            return;
        };
        let JobSlot::Finished(result) = std::mem::take(&mut self.job) else {
            return;
        };
        match result {
            KeyJob::Created(Ok(created)) => self.finish_create(created),
            KeyJob::Opened(Ok(opened)) => self.finish_open(opened),
            KeyJob::Created(Err(error)) | KeyJob::Opened(Err(error)) => {
                self.notice = Some((StatusTone::Error, error.to_string()));
            }
        }
    }

    fn finish_create(&mut self, created: CreatedVault) {
        let mut session = Box::new(Session {
            vault: created.vault,
            contents: VaultContents::default(),
            browser: Browser::default(),
        });
        if let Err(error) = save_session(&self.store, &mut session) {
            self.notice = Some((StatusTone::Error, error));
            return;
        }
        self.last_activity = Instant::now();
        self.screen = Screen::RecoveryKey {
            session,
            key: created.recovery_key,
            has_saved_it: false,
        };
    }

    fn finish_open(&mut self, opened: OpenedVault) {
        let contents = match VaultContents::from_json(&opened.contents) {
            Ok(contents) => contents,
            Err(message) => {
                self.notice = Some((StatusTone::Error, message));
                return;
            }
        };
        let mut session = Box::new(Session {
            vault: opened.vault,
            contents,
            browser: Browser::default(),
        });
        // A reset changed the password in memory; write it out now.
        if matches!(self.screen, Screen::Reset(_)) {
            if let Err(error) = save_session(&self.store, &mut session) {
                self.notice = Some((StatusTone::Error, error));
                return;
            }
            self.notice = Some((
                StatusTone::Success,
                "Password reset. Use the new one from now on.".to_owned(),
            ));
        }
        self.last_activity = Instant::now();
        self.screen = Screen::Unlocked(session);
    }

    /// Forgets the key and the contents; dropping the session wipes the key from memory.
    fn lock(&mut self, notice: Option<(StatusTone, String)>) {
        self.screen = Screen::Locked(UnlockForm::default());
        self.notice = notice;
    }

    fn lock_when_idle(&mut self, ui: &egui::Ui) {
        if !matches!(
            self.screen,
            Screen::Unlocked(_) | Screen::RecoveryKey { .. }
        ) {
            return;
        }
        let is_active =
            ui.input(|input| !input.events.is_empty() || input.pointer.delta() != egui::Vec2::ZERO);
        if is_active {
            self.last_activity = Instant::now();
        }
        let idle = self.last_activity.elapsed();
        if idle >= self.idle_limit {
            let minutes = self.idle_limit.as_secs() / 60;
            self.lock(Some((
                StatusTone::Neutral,
                format!("Locked after {minutes} minutes without use."),
            )));
            return;
        }
        // Wakes the window when the time is up, so an open vault doesn't stay on screen.
        ui.ctx()
            .request_repaint_after(self.idle_limit.saturating_sub(idle));
    }
}

/// Encrypts the contents and replaces the vault file.
fn save_session(store: &VaultStore, session: &mut Session) -> Result<(), String> {
    let json = session.contents.to_json()?;
    let file = session
        .vault
        .seal(&json, &mut rand::rng())
        .map_err(|error| error.to_string())?;
    store.write(&file).map_err(|error| error.to_string())
}

impl Tool for VaultTool {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.finish_job();
        self.lock_when_idle(ui);
        let is_unlocked = matches!(self.screen, Screen::Unlocked(_));
        if is_unlocked && ui.input_mut(|input| input.consume_shortcut(&LOCK_SHORTCUT)) {
            self.lock(None);
        }
        let ctx = ui.ctx().clone();
        let is_working = self.is_working();
        match &mut self.screen {
            Screen::Setup(form) => {
                if let Some(password) =
                    lock_screens::show_setup(ui, form, is_working, self.notice.as_ref())
                {
                    self.start_create(&ctx, password);
                }
            }
            Screen::RecoveryKey {
                key, has_saved_it, ..
            } => {
                if lock_screens::show_recovery_key(ui, key, has_saved_it) {
                    let Screen::RecoveryKey { session, .. } =
                        std::mem::replace(&mut self.screen, Screen::Locked(UnlockForm::default()))
                    else {
                        return;
                    };
                    self.screen = Screen::Unlocked(session);
                }
            }
            Screen::Locked(form) => {
                match lock_screens::show_locked(ui, form, is_working, self.notice.as_ref()) {
                    Some(lock_screens::LockedAction::Unlock(password)) => {
                        self.start_unlock(&ctx, password);
                    }
                    Some(lock_screens::LockedAction::Forgot) => {
                        self.notice = None;
                        self.screen = Screen::Reset(ResetForm::default());
                    }
                    None => {}
                }
            }
            Screen::Reset(form) => {
                match lock_screens::show_reset(ui, form, is_working, self.notice.as_ref()) {
                    Some(lock_screens::ResetAction::Reset(key, password)) => {
                        self.start_reset(&ctx, key, password);
                    }
                    Some(lock_screens::ResetAction::Invalid(message)) => {
                        self.notice = Some((StatusTone::Error, message));
                    }
                    Some(lock_screens::ResetAction::Back) => {
                        self.notice = None;
                        self.screen = Screen::Locked(UnlockForm::default());
                    }
                    None => {}
                }
            }
            Screen::Unlocked(session) => {
                let outcome = browser::show_browser(ui, session, self.notice.as_ref());
                if outcome.is_changed {
                    self.notice = match save_session(&self.store, session) {
                        Ok(()) => outcome
                            .message
                            .map(|message| (StatusTone::Success, message)),
                        Err(error) => Some((StatusTone::Error, error)),
                    };
                } else if let Some(message) = outcome.message {
                    self.notice = Some((StatusTone::Success, message));
                }
                if outcome.wants_lock {
                    self.lock(None);
                }
            }
        }
    }
}
