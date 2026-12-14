//! Drives Saved Clips headlessly against an in-memory vault.

use crate::backend::epoch::{DateTime, Utc};
use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use super::vault::{Clip, MemoryVault};
use super::{SavedClips, queue_capture};
use crate::backend::clock::Clock;
use crate::backend::tasks::step_until;
use crate::panels::handoff::{report_clip_moved, take_clips_for_vault, take_tool_requests};
use crate::panels::registry::ToolId;
use crate::panels::tool::Tool;
use crate::style::install_style;

const NOW: i64 = 1_700_000_000;
const SAMPLE_TOKEN: &str = "tok_1234567890abcdefghijklmnopqrstuv";

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(NOW, 0).unwrap()
}

fn open_with(vault: &MemoryVault) -> Harness<'static, SavedClips> {
    let tool = SavedClips::with_vault(Clock::Fixed(now()), Box::new(vault.clone()));
    let mut harness = Harness::builder()
        .with_context_setup(install_style)
        .with_size(egui::vec2(1100.0, 900.0))
        .build_ui_state(
            |ui, tool: &mut SavedClips| {
                tool.ui(ui);
                tool.background(ui.ctx());
            },
            tool,
        );
    harness.step();
    step_until(&mut harness, |tool| !tool.is_loading());
    harness
}

fn wait_until_stored(
    harness: &mut Harness<'static, SavedClips>,
    vault: &MemoryVault,
    count: usize,
) {
    let vault = vault.clone();
    step_until(harness, move |_| vault.stored().len() == count);
}

fn stored_clip(label: &str, text: &str, is_secret: bool, saved_at: i64) -> Clip {
    Clip {
        id: format!("id-{saved_at}"),
        label: label.to_owned(),
        text: text.to_owned(),
        is_secret,
        saved_at,
    }
}

#[test]
fn starts_empty() {
    let harness = open_with(&MemoryVault::default());
    harness.get_by_label("0 clips");
    harness.get_by_label("Nothing saved yet. Copy something, then press Save clipboard.");
}

#[test]
fn saving_pasted_text_names_hides_and_stores_it() {
    let vault = MemoryVault::default();
    let mut harness = open_with(&vault);
    SAMPLE_TOKEN.clone_into(&mut harness.state_mut().draft_text);
    harness.state_mut().is_draft_secret = true;
    harness.run();
    harness.get_by_label("Save").click();
    harness.run();
    wait_until_stored(&mut harness, &vault, 1);
    let stored = vault.stored();
    assert_eq!(stored[0].label, "Token · 36 chars");
    assert_eq!(stored[0].text, SAMPLE_TOKEN);
    assert!(stored[0].is_secret);
    harness.get_by_label("Saved “Token · 36 chars”.");
    harness.get_by_label("••••••••••••••••");
    assert!(harness.query_by_label(SAMPLE_TOKEN).is_none());
    harness.get_by_label("Copy Token · 36 chars");
    assert_eq!(harness.state().draft_text, "");
}

#[test]
fn typing_a_secret_turns_on_hiding_until_the_switch_is_used() {
    let mut harness = open_with(&MemoryVault::default());
    harness.get_by_label("Or paste it here").click();
    harness.run();
    harness
        .get_by_role_and_label(
            egui::accesskit::Role::MultilineTextInput,
            "Or paste it here",
        )
        .type_text("DB_PASSWORD=hunter2");
    harness.run();
    assert!(harness.state().is_draft_secret);
    harness.get_by_label("Hide as secret").click();
    harness.run();
    assert!(!harness.state().is_draft_secret);
    assert!(harness.state().has_chosen_secrecy);
}

#[test]
fn loads_saved_clips_newest_first_and_reveals_secrets_on_request() {
    let vault = MemoryVault::default();
    vault.clips.lock().unwrap().extend([
        stored_clip("Old link", "https://example.com", false, NOW - 7200),
        stored_clip("Staging DB", "postgres://app:pw@db/app", true, NOW - 60),
    ]);
    let mut harness = open_with(&vault);
    assert_eq!(harness.state().clips[0].label, "Staging DB");
    harness.get_by_label("2 clips");
    harness.get_by_label("Secret · saved 1 minute ago");
    harness.get_by_label("URL · saved 2 hours ago");
    assert!(harness.query_by_label("postgres://app:pw@db/app").is_none());
    harness.get_by_label("Show Staging DB").click();
    harness.run();
    harness.get_by_label("postgres://app:pw@db/app");
    harness.get_by_label("Hide Staging DB");
}

#[test]
fn search_reads_labels_and_open_text_but_not_secrets() {
    let vault = MemoryVault::default();
    vault.clips.lock().unwrap().extend([
        stored_clip("Docs", "https://docs.example.com", false, NOW - 20),
        stored_clip("API key", "key_docs_1234567890abcdef", true, NOW - 10),
    ]);
    let mut harness = open_with(&vault);
    "docs".clone_into(&mut harness.state_mut().query);
    harness.run();
    harness.get_by_label("Copy Docs");
    assert!(harness.query_by_label("Copy API key").is_none());
    "nothing like this".clone_into(&mut harness.state_mut().query);
    harness.run();
    harness.get_by_label("No saved clip matches that search.");
}

#[test]
fn a_shortcut_capture_is_saved_and_opened_for_renaming() {
    let vault = MemoryVault::default();
    let mut harness = open_with(&vault);
    queue_capture(
        &harness.ctx,
        Ok("https://staging.example.com/login".to_owned()),
    );
    harness.run();
    wait_until_stored(&mut harness, &vault, 1);
    assert_eq!(vault.stored()[0].label, "staging.example.com");
    let editing = harness
        .state()
        .editing
        .as_ref()
        .expect("the new clip is being renamed");
    assert_eq!(editing.label, "staging.example.com");
    harness.state_mut().editing.as_mut().unwrap().label = "Staging login".to_owned();
    harness.get_by_label("Done").click();
    harness.run();
    let vault_for_wait = vault.clone();
    step_until(&mut harness, move |_| {
        vault_for_wait.stored()[0].label == "Staging login"
    });
    harness.get_by_label("Copy Staging login");
}

#[test]
fn an_empty_clipboard_is_explained() {
    let mut harness = open_with(&MemoryVault::default());
    queue_capture(
        &harness.ctx,
        Err("The clipboard has no text to save.".to_owned()),
    );
    harness.run();
    harness.get_by_label("The clipboard has no text to save.");
    assert_eq!(harness.state().clips.len(), 0);
}

#[test]
fn delete_asks_first_then_removes_from_the_vault() {
    let vault = MemoryVault::default();
    vault
        .clips
        .lock()
        .unwrap()
        .push(stored_clip("Note", "call Alice", false, NOW - 5));
    let mut harness = open_with(&vault);
    harness.get_by_label("Delete Note").click();
    harness.run();
    harness.get_by_label("Delete for good?");
    harness.get_by_label("Keep it").click();
    harness.run();
    assert_eq!(harness.state().clips.len(), 1);
    harness.get_by_label("Delete Note").click();
    harness.run();
    harness.get_by_label("Delete Note for good").click();
    harness.run();
    wait_until_stored(&mut harness, &vault, 0);
    harness.get_by_label("Deleted “Note”.");
}

#[test]
fn a_clip_moved_to_the_vault_is_deleted_only_once_the_vault_saved_it() {
    let vault = MemoryVault::default();
    vault
        .clips
        .lock()
        .unwrap()
        .push(stored_clip("Staging token", SAMPLE_TOKEN, true, NOW));
    let mut harness = open_with(&vault);
    harness
        .get_by_label("Move Staging token to the Vault")
        .click();
    harness.run();
    let sent = take_clips_for_vault(&harness.ctx);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].label, "Staging token");
    assert_eq!(sent[0].text, SAMPLE_TOKEN);
    assert_eq!(take_tool_requests(&harness.ctx), [ToolId::Vault]);
    harness.get_by_label("1 clip");

    report_clip_moved(&harness.ctx, sent[0].clip_id.clone());
    harness.run();
    wait_until_stored(&mut harness, &vault, 0);
    harness.get_by_label("0 clips");
    harness.get_by_label_contains("Moved “Staging token” to the vault");
}
