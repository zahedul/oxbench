//! Drives the Vault headlessly: create, save the recovery key, add items, lock, unlock, reset.

use std::path::{Path, PathBuf};
use std::time::Duration;

use eframe::egui;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use super::{Screen, VaultTool};
use crate::backend::tasks::step_until;
use crate::backend::vault::entries::EntryKind;
use crate::backend::vault::sealed::KdfCost;
use crate::backend::vault::store::VaultStore;
use crate::panels::handoff::{ClipForVault, send_clip_to_vault, take_moved_clips};
use crate::panels::tool::Tool;
use crate::style::install_style;
use crate::test_support::plain_password;

const TEST_COST: KdfCost = KdfCost {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};
const PASSWORD: &str = "correct horse battery";

fn temp_folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("oxbench-vault-ui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn open_vault_tool(folder: &Path, idle_limit: Duration) -> Harness<'static, VaultTool> {
    let tool = VaultTool::new(VaultStore::in_folder(folder), TEST_COST, Some(idle_limit));
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 1100.0))
        .with_context_setup(install_style)
        .build_ui_state(|ui, tool: &mut VaultTool| tool.ui(ui), tool);
    harness.run();
    harness
}

fn type_into(harness: &mut Harness<'_, VaultTool>, hint: &str, text: &str) {
    harness.get_by_label(hint).focus();
    harness.run();
    harness.get_by_label(hint).type_text(text);
    harness.run();
}

fn is_unlocked(tool: &VaultTool) -> bool {
    matches!(tool.screen, Screen::Unlocked(_))
}

/// Chooses the password and moves on to the recovery key step.
fn choose_password(harness: &mut Harness<'_, VaultTool>) {
    harness.get_by_label("Create your vault");
    type_into(harness, "Master password", PASSWORD);
    type_into(harness, "Confirm password", PASSWORD);
    harness.get_by_label("Matches");
    harness
        .get_by_label("I understand I need my recovery key if I lose access")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Continue to recovery key")
        .click();
    step_until(harness, |tool| {
        matches!(tool.screen, Screen::RecoveryKey(_))
    });
    harness.get_by_label("Save your recovery key");
}

fn shown_recovery_key(harness: &Harness<'_, VaultTool>) -> (String, String) {
    let Screen::RecoveryKey(pending) = &harness.state().screen else {
        panic!("the recovery key step should be showing");
    };
    let key = &pending.created.recovery_key;
    (key.grouped().to_string(), key.last_group().to_owned())
}

/// Creates a vault, saves the recovery key and opens it. Returns the recovery key.
fn create_vault(harness: &mut Harness<'_, VaultTool>) -> String {
    choose_password(harness);
    let (key, last_group) = shown_recovery_key(harness);
    type_into(
        harness,
        "Confirm the last 4 characters",
        &last_group.to_lowercase(),
    );
    harness
        .get_by_role_and_label(Role::Button, "Open my vault")
        .click();
    harness.run();
    assert!(is_unlocked(harness.state()));
    key
}

fn session<'h>(harness: &'h mut Harness<'_, VaultTool>) -> &'h mut super::Session {
    let Screen::Unlocked(session) = &mut harness.state_mut().screen else {
        panic!("the vault should be open");
    };
    session
}

/// Opens New item, fills in a login through the form's state, and saves it with the button.
fn add_login(harness: &mut Harness<'_, VaultTool>, name: &str, username: &str, password: &str) {
    harness
        .get_by_role_and_label(Role::Button, "+ New item")
        .click();
    harness.run();
    let draft = session(harness).browser.draft.as_mut().unwrap();
    name.clone_into(&mut draft.entry.name);
    username.clone_into(&mut draft.entry.fields[1].value);
    password.clone_into(&mut draft.entry.fields[2].value);
    harness.run();
    harness.get_by_label_contains("Save to vault").click();
    harness.run();
}

#[test]
fn a_new_vault_saves_items_and_reopens_with_the_password() {
    let folder = temp_folder("create");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    harness.get_by_label("No items yet. Add one with + New item.");
    harness.get_by_label_contains("Your vault is ready.");
    let password = plain_password();
    add_login(&mut harness, "GitHub", "ada", &password);
    harness.get_by_label("Saved to vault · GitHub");
    harness.get_by_label("ada");
    assert!(
        harness.query_by_label(&password).is_none(),
        "the password is masked"
    );

    let file = std::fs::read(folder.join("vault.oxv")).unwrap();
    assert!(
        !file
            .windows(password.len())
            .any(|window| window == password.as_bytes())
    );

    harness.get_by_label_contains("Lock now").click();
    harness.run();
    harness.get_by_label("Vault is locked");
    type_into(&mut harness, "Master password", "wrong password!");
    harness.key_press(egui::Key::Enter);
    step_until(&mut harness, |tool| !tool.is_working());
    harness.run();
    harness.get_by_label("That password doesn't open this vault.");

    type_into(&mut harness, "Master password", PASSWORD);
    harness
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut harness, is_unlocked);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "GitHub");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn revealing_and_copying_a_secret() {
    let folder = temp_folder("reveal");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    add_login(&mut harness, "Mail", "me", "hunter2-hunter2");
    harness.get_by_label("Show Password").click();
    harness.run();
    harness.get_by_label("hunter2-hunter2");
    harness.get_by_label("Copy Password").click();
    harness.run();
    harness.get_by_label_contains("Copied Password.");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn search_finds_names_but_never_secret_values() {
    let folder = temp_folder("search");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    add_login(&mut harness, "GitHub", "ada", "unique-secret-42");
    add_login(&mut harness, "Mail", "me", "another-secret-7");
    "unique-secret".clone_into(&mut session(&mut harness).browser.query);
    harness.run();
    harness.get_by_label("Nothing matches.");
    "git".clone_into(&mut session(&mut harness).browser.query);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Mail")
            .is_none()
    );
    harness.get_by_role_and_label(Role::Button, "GitHub");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_vault_locks_itself_when_idle() {
    let folder = temp_folder("idle");
    let mut harness = open_vault_tool(&folder, Duration::from_millis(200));
    create_vault(&mut harness);
    std::thread::sleep(Duration::from_millis(300));
    harness.run();
    harness.get_by_label("Vault is locked");
    harness.get_by_label_contains("without use");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn input_after_the_idle_time_does_not_keep_the_vault_open() {
    let folder = temp_folder("idle-input");
    let mut harness = open_vault_tool(&folder, Duration::from_millis(200));
    create_vault(&mut harness);
    std::thread::sleep(Duration::from_millis(300));
    harness.event(egui::Event::PointerMoved(egui::pos2(40.0, 40.0)));
    harness.run();
    harness.get_by_label("Vault is locked");
    harness.get_by_label_contains("without use");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_recovery_key_resets_a_forgotten_password() {
    let folder = temp_folder("reset");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    let recovery_key = create_vault(&mut harness);
    add_login(&mut harness, "Bank", "me", "bank-password-1");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::L);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Use recovery key")
        .click();
    harness.run();
    type_into(&mut harness, "Recovery key", &recovery_key.to_lowercase());
    type_into(&mut harness, "New password", "brand new password");
    type_into(&mut harness, "Type it again", "brand new password");
    harness
        .get_by_role_and_label(Role::Button, "Reset password")
        .click();
    step_until(&mut harness, is_unlocked);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Bank");
    harness.get_by_label_contains("Password reset.");

    let mut reopened = open_vault_tool(&folder, Duration::from_secs(300));
    type_into(&mut reopened, "Master password", "brand new password");
    reopened
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut reopened, is_unlocked);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn starred_items_come_first_have_a_filter_and_stay_starred() {
    let folder = temp_folder("favorites");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    add_login(&mut harness, "Bank", "me", &plain_password());
    add_login(&mut harness, "Mail", "me", &plain_password());
    assert!(harness.query_by_label("Favorites").is_none());
    harness.get_by_role_and_label(Role::Button, "Bank").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Add item to favorites")
        .click();
    harness.run();
    harness.get_by_label_contains("Added to favorites");
    harness.get_by_label("Favorites").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Bank")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Mail")
            .is_none(),
        "the Favorites filter lists only starred items"
    );

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::L);
    harness.run();
    type_into(&mut harness, "Master password", PASSWORD);
    harness
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut harness, is_unlocked);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Remove item from favorites")
        .click();
    harness.run();
    harness.get_by_label_contains("Removed from favorites");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_damaged_vault_is_reported_and_left_alone() {
    let folder = temp_folder("damaged");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("vault.oxv");
    std::fs::write(&path, b"OXVAULT\0\x01 not really a vault").unwrap();
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    type_into(&mut harness, "Master password", PASSWORD);
    harness
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut harness, |tool| !tool.is_working());
    harness.run();
    harness.get_by_label_contains("The vault file is damaged");
    assert_eq!(
        std::fs::read(&path).unwrap(),
        b"OXVAULT\0\x01 not really a vault"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn nothing_is_saved_until_the_recovery_key_is_confirmed() {
    let folder = temp_folder("confirm");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    choose_password(&mut harness);
    assert!(!folder.join("vault.oxv").exists());
    type_into(&mut harness, "Confirm the last 4 characters", "ZZZZ");
    assert!(
        harness
            .get_by_role_and_label(Role::Button, "Open my vault")
            .accesskit_node()
            .is_disabled()
    );

    harness.get_by_role_and_label(Role::Button, "Back").click();
    harness.run();
    harness.get_by_label("Create your vault");
    assert!(!folder.join("vault.oxv").exists());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn auto_lock_can_be_switched_off_when_creating_the_vault() {
    let folder = temp_folder("no-auto-lock");
    let mut harness = open_vault_tool(&folder, Duration::from_millis(200));
    harness.get_by_label("Auto-lock").click();
    harness.run();
    create_vault(&mut harness);
    std::thread::sleep(Duration::from_millis(300));
    harness.run();
    assert!(is_unlocked(harness.state()), "auto-lock is off");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn undo_takes_back_the_last_save() {
    let folder = temp_folder("undo");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    add_login(&mut harness, "GitHub", "ada", &plain_password());
    harness.get_by_role_and_label(Role::Button, "Undo").click();
    harness.run();
    assert_eq!(
        session(&mut harness).contents.entries.len(),
        0,
        "the new item is gone"
    );
    harness.get_by_label_contains("Undid the save of \"GitHub\"");
    std::fs::remove_dir_all(&folder).unwrap();
}

fn open_password_change(harness: &mut Harness<'_, VaultTool>) {
    harness
        .get_by_role_and_label(Role::Button, "Vault settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Change master password")
        .click();
    harness.run();
    harness.get_by_label("Change master password");
}

fn submit_password_change(harness: &mut Harness<'_, VaultTool>, current: &str, new: &str) {
    type_into(harness, "Current password", current);
    type_into(harness, "New password", new);
    type_into(harness, "Confirm new password", new);
    harness
        .get_by_role_and_label(Role::Button, "Change password")
        .click();
    step_until(harness, |tool| !tool.is_working());
    harness.run();
}

#[test]
fn the_master_password_can_be_changed_from_the_settings() {
    let folder = temp_folder("change-password");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    add_login(&mut harness, "Bank", "me", "bank-password-1");
    open_password_change(&mut harness);

    submit_password_change(&mut harness, "not the password", "brand new password");
    harness.get_by_label("That isn't the current password.");

    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    type_into(&mut harness, "Master password", PASSWORD);
    harness
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut harness, is_unlocked);
    harness.run();
    open_password_change(&mut harness);
    submit_password_change(&mut harness, PASSWORD, "brand new password");
    harness.get_by_label_contains("Password changed.");
    harness.get_by_role_and_label(Role::Button, "Bank");

    let mut reopened = open_vault_tool(&folder, Duration::from_secs(300));
    type_into(&mut reopened, "Master password", PASSWORD);
    reopened.key_press(egui::Key::Enter);
    step_until(&mut reopened, |tool| !tool.is_working());
    reopened.run();
    reopened.get_by_label("That password doesn't open this vault.");

    let mut reopened = open_vault_tool(&folder, Duration::from_secs(300));
    type_into(&mut reopened, "Master password", "brand new password");
    reopened
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut reopened, is_unlocked);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn auto_lock_can_be_switched_from_the_settings() {
    let folder = temp_folder("auto-lock-setting");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    harness
        .get_by_role_and_label(Role::Button, "Vault settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Auto-lock")
        .click();
    harness.run();
    harness.get_by_label("After").click();
    harness.run();
    harness.get_by_label("15 minutes").click();
    harness.run();
    assert_eq!(
        session(&mut harness).contents.settings.auto_lock_minutes,
        15
    );
    harness.get_by_label_contains("locks after 15 minutes without use");
    harness.get_by_label("Lock automatically").click();
    harness.run();
    assert!(!session(&mut harness).contents.settings.should_auto_lock);
    harness.get_by_label_contains("Auto-lock is off.");
    std::fs::remove_dir_all(&folder).unwrap();
}

fn open_settings_section(harness: &mut Harness<'_, VaultTool>, menu_item: &str) {
    harness
        .get_by_role_and_label(Role::Button, "Vault settings")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, menu_item)
        .click();
    harness.run();
}

/// The new key shown on the settings page, and the last group to type back.
fn pending_recovery_key(harness: &mut Harness<'_, VaultTool>) -> (String, String) {
    let page = session(harness).settings.as_ref().unwrap();
    let key = &page.pending.as_ref().unwrap().recovery_key;
    (key.grouped().to_string(), key.last_group().to_owned())
}

fn unlocks_with_recovery_key(folder: &Path, recovery_key: &str) -> bool {
    let file = std::fs::read(folder.join("vault.oxv")).unwrap();
    let key = crate::backend::vault::recovery::RecoveryKey::parse(recovery_key).unwrap();
    crate::backend::vault::sealed::UnlockedVault::unlock_with_recovery_key(&file, &key).is_ok()
}

#[test]
fn a_new_recovery_key_replaces_the_old_one_once_confirmed() {
    let folder = temp_folder("new-recovery-key");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    let old_key = create_vault(&mut harness);
    open_settings_section(&mut harness, "Recovery key");
    type_into(&mut harness, "Current password", PASSWORD);
    harness
        .get_by_role_and_label(Role::Button, "Create new recovery key")
        .click();
    step_until(&mut harness, |tool| !tool.is_working());
    harness.run();
    harness.get_by_label("Save your new recovery key");
    let (new_key, last_group) = pending_recovery_key(&mut harness);
    assert!(
        unlocks_with_recovery_key(&folder, &old_key),
        "nothing is written before the key is confirmed"
    );

    type_into(&mut harness, "Confirm the last 4 characters", &last_group);
    harness
        .get_by_role_and_label(Role::Button, "Use the new key")
        .click();
    harness.run();
    harness.get_by_label_contains("New recovery key in place.");
    assert!(unlocks_with_recovery_key(&folder, &new_key));
    assert!(!unlocks_with_recovery_key(&folder, &old_key));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn cancelling_a_password_and_key_change_keeps_both() {
    let folder = temp_folder("cancel-key-change");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    let old_key = create_vault(&mut harness);
    open_password_change(&mut harness);
    type_into(&mut harness, "Current password", PASSWORD);
    type_into(&mut harness, "New password", "brand new password");
    type_into(&mut harness, "Confirm new password", "brand new password");
    harness
        .get_by_label("Also create a new recovery key")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Change password")
        .click();
    step_until(&mut harness, |tool| !tool.is_working());
    harness.run();
    harness.get_by_label("Save your new recovery key");
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    harness.get_by_label_contains("Nothing changed.");
    assert!(unlocks_with_recovery_key(&folder, &old_key));
    let file = std::fs::read(folder.join("vault.oxv")).unwrap();
    assert!(crate::backend::vault::sealed::UnlockedVault::unlock(&file, PASSWORD).is_ok());
    std::fs::remove_dir_all(&folder).unwrap();
}

fn send_clip(harness: &Harness<'_, VaultTool>) {
    send_clip_to_vault(
        &harness.ctx,
        ClipForVault {
            clip_id: "clip-1".to_owned(),
            label: "Staging token".to_owned(),
            text: "tok_staging_value".to_owned(),
        },
    );
}

#[test]
fn a_clip_waits_for_unlock_then_saves_as_a_secure_note() {
    let folder = temp_folder("clip-move");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::L);
    harness.run();
    send_clip(&harness);
    harness.run();
    harness.get_by_label("Vault is locked");

    type_into(&mut harness, "Master password", PASSWORD);
    harness
        .get_by_role_and_label(Role::Button, "Unlock vault")
        .click();
    step_until(&mut harness, is_unlocked);
    harness.run();
    let draft = session(&mut harness).browser.draft.as_ref().unwrap();
    assert_eq!(draft.entry.kind, EntryKind::SecureNote);
    assert_eq!(draft.entry.name, "Staging token");
    assert_eq!(draft.entry.field("Note"), Some("tok_staging_value"));
    assert!(
        take_moved_clips(&harness.ctx).is_empty(),
        "not moved before saving"
    );

    harness.get_by_label_contains("Save to vault").click();
    harness.run();
    assert_eq!(take_moved_clips(&harness.ctx), ["clip-1"]);
    harness.get_by_label_contains("Moved \"Staging token\" from Saved Clips.");
    let entries = &session(&mut harness).contents.entries;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].field("Note"), Some("tok_staging_value"));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn cancelling_a_moved_clip_keeps_it_in_saved_clips() {
    let folder = temp_folder("clip-cancel");
    let mut harness = open_vault_tool(&folder, Duration::from_secs(300));
    create_vault(&mut harness);
    send_clip(&harness);
    send_clip(&harness);
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Cancel")
        .click();
    harness.run();
    harness.run();
    assert!(
        session(&mut harness).browser.draft.is_none(),
        "the same clip sent twice opens once"
    );
    assert_eq!(take_moved_clips(&harness.ctx), Vec::<String>::new());
    assert_eq!(session(&mut harness).contents.entries.len(), 0);
    std::fs::remove_dir_all(&folder).unwrap();
}
