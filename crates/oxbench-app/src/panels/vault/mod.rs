//! Vault: logins, API keys, SSH keys and other secrets in one encrypted file, opened with the
//! user's password or recovery key. Key derivation is slow on purpose, so it runs on a
//! background thread; everything else happens on the UI thread.

mod browser;
mod clipboard;
mod custom_fields;
mod detail;
mod editor;
mod env_table;
mod idle;
mod key_changes;
mod lock_screens;
mod note_editor;
mod settings;
mod setup_wizard;

#[cfg(test)]
mod tests;

use std::collections::VecDeque;
use std::time::Duration;

use idle::IdleClock;

use crate::panels::handoff::{ClipForVault, report_clip_moved, take_clips_for_vault};

use eframe::egui;

use crate::APP_NAME;
use crate::backend::save_file::SaveOutcome;
use crate::backend::tasks::JobSlot;
use crate::backend::vault::VaultError;
use crate::backend::vault::entries::{VaultContents, VaultSettings};
use crate::backend::vault::recovery::RecoveryKey;
use crate::backend::vault::sealed::{CreatedVault, KdfCost, OpenedVault, UnlockedVault};
use crate::backend::vault::store::VaultStore;
use crate::components::status::StatusTone;
use crate::panels::tool::Tool;
use browser::Browser;
use lock_screens::{ResetForm, UnlockForm};
use settings::SettingsPage;
use setup_wizard::{RecoveryAction, RecoveryForm, SetupAction, SetupForm};

const LOCK_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::L);

/// What the background thread hands back after deriving a key.
enum KeyJob {
    Created(Result<CreatedVault, VaultError>),
    Opened(Result<OpenedVault, VaultError>),
    /// The vault with a new password or recovery key, once the current password checked out.
    KeysChanged(Result<key_changes::ChangedKeys, VaultError>),
}

/// The open vault: its key, what it holds, and how it is being browsed.
pub struct Session {
    vault: UnlockedVault,
    contents: VaultContents,
    browser: Browser,
    /// Open in place of the browser while the user is in the vault settings.
    settings: Option<SettingsPage>,
}

/// A vault made in memory but not yet saved: it is written only once the user has typed back
/// the end of the recovery key, so going Back leaves nothing on disk.
pub struct PendingVault {
    created: CreatedVault,
    setup: SetupForm,
    form: RecoveryForm,
}

enum Screen {
    Setup(SetupForm),
    /// Shown once, right after the keys are made.
    RecoveryKey(Box<PendingVault>),
    Locked(UnlockForm),
    Reset(ResetForm),
    Unlocked(Box<Session>),
}

pub struct VaultTool {
    store: VaultStore,
    cost: KdfCost,
    /// Tests set a short idle limit here; otherwise the vault's own setting decides.
    idle_limit_override: Option<Duration>,
    screen: Screen,
    job: JobSlot<KeyJob>,
    idle_clock: IdleClock,
    notice: Option<(StatusTone, String)>,
    /// Clips sent from Saved Clips, opened one at a time as new secure notes once unlocked.
    waiting_clips: VecDeque<ClipForVault>,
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
        Self::new(VaultStore::in_folder(&folder), KdfCost::RECOMMENDED, None)
    }
}

impl VaultTool {
    pub fn new(store: VaultStore, cost: KdfCost, idle_limit_override: Option<Duration>) -> Self {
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
            idle_limit_override,
            screen,
            job: JobSlot::default(),
            idle_clock: IdleClock::new(),
            waiting_clips: VecDeque::new(),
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
            KeyJob::KeysChanged(Ok(changed)) => self.finish_key_change(changed),
            KeyJob::KeysChanged(Err(VaultError::WrongPassword)) => {
                self.notice = Some((
                    StatusTone::Error,
                    "That isn't the current password.".to_owned(),
                ));
            }
            KeyJob::Created(Err(error))
            | KeyJob::Opened(Err(error))
            | KeyJob::KeysChanged(Err(error)) => {
                self.notice = Some((StatusTone::Error, error.to_string()));
            }
        }
    }

    fn finish_create(&mut self, created: CreatedVault) {
        let Screen::Setup(setup) =
            std::mem::replace(&mut self.screen, Screen::Setup(SetupForm::default()))
        else {
            return;
        };
        self.notice = None;
        self.screen = Screen::RecoveryKey(Box::new(PendingVault {
            created,
            setup,
            form: RecoveryForm::default(),
        }));
    }

    fn handle_recovery_action(&mut self, action: RecoveryAction) {
        match action {
            RecoveryAction::Open => {
                let Screen::RecoveryKey(pending) =
                    std::mem::replace(&mut self.screen, Screen::Setup(SetupForm::default()))
                else {
                    return;
                };
                self.open_new_vault(pending);
            }
            RecoveryAction::Back => {
                let Screen::RecoveryKey(pending) =
                    std::mem::replace(&mut self.screen, Screen::Setup(SetupForm::default()))
                else {
                    return;
                };
                self.notice = None;
                self.screen = Screen::Setup(pending.setup);
            }
            RecoveryAction::Saved(SaveOutcome::Saved { file_name }) => {
                self.notice = Some((
                    StatusTone::Success,
                    format!("Saved {file_name}. Move it somewhere safe, then delete this copy."),
                ));
            }
            RecoveryAction::Saved(SaveOutcome::Failed { message }) => {
                self.notice = Some((StatusTone::Error, message));
            }
        }
    }

    /// Saves the new vault, empty but for its settings, and opens it.
    fn open_new_vault(&mut self, pending: Box<PendingVault>) {
        let PendingVault {
            created,
            setup,
            form,
        } = *pending;
        let mut session = Box::new(Session {
            vault: created.vault,
            contents: VaultContents {
                settings: VaultSettings {
                    should_auto_lock: setup.should_auto_lock,
                    ..VaultSettings::default()
                },
                ..VaultContents::default()
            },
            browser: Browser::default(),
            settings: None,
        });
        if let Err(error) = save_session(&self.store, &mut session) {
            self.notice = Some((StatusTone::Error, error));
            self.screen = Screen::RecoveryKey(Box::new(PendingVault {
                created: CreatedVault {
                    vault: session.vault,
                    recovery_key: created.recovery_key,
                },
                setup,
                form,
            }));
            return;
        }
        self.notice = Some((
            StatusTone::Success,
            "Your vault is ready. Add your first item with + New item.".to_owned(),
        ));
        self.idle_clock.reset();
        self.screen = Screen::Unlocked(session);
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
            settings: None,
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
        self.idle_clock.reset();
        self.screen = Screen::Unlocked(session);
    }

    /// Forgets the key and the contents; dropping the session wipes the key from memory.
    fn lock(&mut self, notice: Option<(StatusTone, String)>) {
        self.screen = Screen::Locked(UnlockForm::default());
        self.notice = notice;
    }

    /// Starts a secure note from the next clip, unless the vault is locked or busy with a page.
    fn open_waiting_clip(&mut self, ctx: &egui::Context) {
        for clip in take_clips_for_vault(ctx) {
            let is_waiting = self.waiting_clips.iter().any(|w| w.clip_id == clip.clip_id);
            if !is_waiting {
                self.waiting_clips.push_back(clip);
            }
        }
        let Screen::Unlocked(session) = &mut self.screen else {
            return;
        };
        if session.settings.is_some() || session.browser.draft.is_some() {
            return;
        }
        if let Some(clip) = self.waiting_clips.pop_front() {
            session.browser.open_clip_draft(clip);
            self.notice = None;
        }
    }

    fn lock_when_idle(&mut self, ui: &egui::Ui) {
        let Screen::Unlocked(session) = &self.screen else {
            return;
        };
        let settings = session.contents.settings;
        if !settings.should_auto_lock {
            return;
        }
        let idle_limit = self
            .idle_limit_override
            .unwrap_or(Duration::from_mins(u64::from(
                settings.auto_lock_minutes.max(1),
            )));
        let has_lost_focus = ui.input(|input| input.viewport().focused == Some(false));
        if has_lost_focus {
            self.lock(Some((
                StatusTone::Neutral,
                "Locked when Oxbench lost focus.".to_owned(),
            )));
            return;
        }
        // Checked before this frame's input counts as use: the first mouse move after waking
        // must not keep a vault open that should already have locked.
        let idle = self.idle_clock.idle();
        if idle.has_slept {
            self.lock(Some((
                StatusTone::Neutral,
                "Locked while the computer was asleep.".to_owned(),
            )));
            return;
        }
        if idle.elapsed >= idle_limit {
            let minutes = idle_limit.as_secs() / 60;
            let unit = if minutes == 1 { "minute" } else { "minutes" };
            self.lock(Some((
                StatusTone::Neutral,
                format!("Locked after {minutes} {unit} without use."),
            )));
            return;
        }
        let is_active =
            ui.input(|input| !input.events.is_empty() || input.pointer.delta() != egui::Vec2::ZERO);
        if is_active {
            self.idle_clock.reset();
        }
        // Wakes the window when the time is up, so an open vault doesn't stay on screen.
        ui.ctx()
            .request_repaint_after(idle_limit.saturating_sub(idle.elapsed));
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
        self.open_waiting_clip(&ctx);
        let is_working = self.is_working();
        match &mut self.screen {
            Screen::Setup(form) => {
                match setup_wizard::show_password_step(ui, form, is_working, self.notice.as_ref()) {
                    Some(SetupAction::Continue(password)) => self.start_create(&ctx, password),
                    Some(SetupAction::Cancel) => {
                        self.notice = None;
                        *form = SetupForm::default();
                    }
                    None => {}
                }
            }
            Screen::RecoveryKey(pending) => {
                let action = setup_wizard::show_recovery_step(
                    ui,
                    &pending.created.recovery_key,
                    &mut pending.form,
                    self.notice.as_ref(),
                );
                if let Some(action) = action {
                    self.handle_recovery_action(action);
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
                if let Some(page) = &mut session.settings {
                    let action = settings::show_settings(
                        ui,
                        page,
                        session.contents.settings,
                        session.contents.entries.len(),
                        is_working,
                        self.notice.as_ref(),
                    );
                    if let Some(action) = action {
                        self.handle_settings_action(action, &ctx);
                    }
                    return;
                }
                let outcome = browser::show_browser(ui, session, self.notice.as_ref());
                if let Some(section) = outcome.open_settings {
                    session.settings = Some(SettingsPage::new(section));
                    self.notice = None;
                }
                if outcome.is_changed {
                    self.notice = match save_session(&self.store, session) {
                        Ok(()) => {
                            if let Some(clip_id) = outcome.moved_clip {
                                report_clip_moved(&ctx, clip_id);
                            }
                            outcome
                                .message
                                .map(|message| (StatusTone::Success, message))
                        }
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
