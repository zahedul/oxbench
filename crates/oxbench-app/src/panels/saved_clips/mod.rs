//! Saved Clips: keep what someone sent you (a token, a link, a note) with a label to find it
//! by. The global shortcut saves the clipboard from any app. Clips are stored unencrypted in a
//! file only the user's account can read; the Vault is for secrets that need encryption.

mod clip_file;
#[cfg(test)]
mod tests;
mod vault;

use std::collections::HashSet;

use crate::backend::clips::{ClipKind, classify_clip, looks_secret, matches_query, suggest_label};
use crate::backend::epoch::{DateTime, Utc, describe_relative};
use eframe::egui;

use crate::backend::clock::Clock;
use crate::backend::desktop::save_shortcut_label;
use crate::components::card::card_frame;
use crate::components::chip::show_switch;
use crate::components::copy_button::show_copy_text_button;
use crate::components::form::show_row_label;
use crate::components::icon_button::{primary_button, show_icon_button, show_small_button};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::panels::handoff::{ClipForVault, send_clip_to_vault, take_moved_clips};
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font};
use crate::style::icons;
use crate::style::palette::Palette;
use vault::{Clip, ClipVault, Reply, VaultWorker};

const CARD_GAP: f32 = 16.0;
const FORM_SHARE: f32 = 0.38;
const MIN_FORM_WIDTH: f32 = 300.0;
const MIN_BODY_HEIGHT: f32 = 200.0;
const FIELD_HEIGHT: f32 = 40.0;
const BUTTON_HEIGHT: f32 = 40.0;
const DRAFT_ROWS: usize = 5;
const MASK: &str = "••••••••••••••••";
/// Where captures from the global shortcut wait until the tool's next frame.
const CAPTURE_QUEUE: &str = "saved_clips_captures";

/// Reads the clipboard as text, explaining when there is none.
pub fn read_clipboard_text() -> Result<String, String> {
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|error| format!("The clipboard couldn't be opened: {error}"))?;
    match clipboard.get_text() {
        Ok(text) if !text.trim().is_empty() => Ok(text),
        Ok(_) | Err(arboard::Error::ContentNotAvailable) => {
            Err("The clipboard has no text to save.".to_owned())
        }
        Err(error) => Err(format!("The clipboard couldn't be read: {error}")),
    }
}

/// Hands a clipboard capture to the tool, which saves it on its next frame.
pub fn queue_capture(ctx: &egui::Context, capture: Result<String, String>) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Vec<Result<String, String>>>(egui::Id::unique(
            CAPTURE_QUEUE,
        ))
        .push(capture);
    });
}

fn take_captures(ctx: &egui::Context) -> Vec<Result<String, String>> {
    ctx.data_mut(|data| {
        data.remove_temp::<Vec<Result<String, String>>>(egui::Id::unique(CAPTURE_QUEUE))
            .unwrap_or_default()
    })
}

enum LoadState {
    Loading,
    Ready,
    Failed(String),
}

struct LabelEdit {
    id: String,
    label: String,
    is_secret: bool,
}

/// What a clip row asks for when one of its buttons is clicked.
enum RowAction {
    ToggleReveal(String),
    StartEdit(String),
    SaveEdit,
    CancelEdit,
    AskDelete(String),
    ConfirmDelete(String),
    CancelDelete,
    MoveToVault(String),
}

pub struct SavedClips {
    clock: Clock,
    /// Handed to the worker on the first frame, when a context is at hand.
    vault: Option<Box<dyn ClipVault>>,
    worker: Option<VaultWorker>,
    load_state: LoadState,
    /// Newest first.
    clips: Vec<Clip>,
    draft_text: String,
    draft_label: String,
    is_draft_secret: bool,
    /// Once the switch is touched, pasted text no longer decides it.
    has_chosen_secrecy: bool,
    query: String,
    revealed: HashSet<String>,
    editing: Option<LabelEdit>,
    deleting: Option<String>,
    notice: Option<(StatusTone, String)>,
}

impl Default for SavedClips {
    fn default() -> Self {
        Self::new(Clock::System, default_vault())
    }
}

/// Tests never touch the real data folder.
#[cfg(not(test))]
fn default_vault() -> Box<dyn ClipVault> {
    Box::new(clip_file::open_clip_file())
}

#[cfg(test)]
fn default_vault() -> Box<dyn ClipVault> {
    Box::new(vault::MemoryVault::default())
}

impl SavedClips {
    fn new(clock: Clock, vault: Box<dyn ClipVault>) -> Self {
        Self {
            clock,
            vault: Some(vault),
            worker: None,
            load_state: LoadState::Loading,
            clips: Vec::new(),
            draft_text: String::new(),
            draft_label: String::new(),
            is_draft_secret: false,
            has_chosen_secrecy: false,
            query: String::new(),
            revealed: HashSet::new(),
            editing: None,
            deleting: None,
            notice: None,
        }
    }

    fn start_worker(&mut self, ctx: &egui::Context) {
        let Some(vault) = self.vault.take() else {
            return;
        };
        match VaultWorker::start(ctx, vault) {
            Ok(worker) => self.worker = Some(worker),
            Err(message) => self.load_state = LoadState::Failed(message),
        }
    }

    fn handle_replies(&mut self) {
        let Some(worker) = &self.worker else {
            return;
        };
        for reply in worker.take_replies() {
            match reply {
                Reply::Loaded(Ok(loaded)) => {
                    self.merge_loaded(loaded);
                    self.load_state = LoadState::Ready;
                }
                Reply::Loaded(Err(message)) => self.load_state = LoadState::Failed(message),
                Reply::Failed(message) => self.notice = Some((StatusTone::Error, message)),
            }
        }
    }

    /// Clips saved before loading finished are kept alongside the loaded ones.
    fn merge_loaded(&mut self, loaded: Vec<Clip>) {
        let added_meanwhile: Vec<Clip> = self
            .clips
            .drain(..)
            .filter(|clip| !loaded.iter().any(|saved| saved.id == clip.id))
            .collect();
        self.clips = loaded;
        self.clips.extend(added_meanwhile);
        self.clips
            .sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then(b.id.cmp(&a.id)));
    }

    fn handle_captures(&mut self, ctx: &egui::Context) {
        for capture in take_captures(ctx) {
            match capture {
                Ok(text) => {
                    let id = self.add_clip(text, None, None);
                    // Opens the new clip's label, ready to be renamed.
                    self.start_edit(&id);
                }
                Err(message) => self.notice = Some((StatusTone::Warning, message)),
            }
        }
    }

    /// Saves `text`, naming and classifying it when no choice was made. Returns its id.
    fn add_clip(&mut self, text: String, label: Option<String>, is_secret: Option<bool>) -> String {
        let now = self.clock.now();
        let label = label
            .filter(|label| !label.trim().is_empty())
            .unwrap_or_else(|| suggest_label(&text));
        let clip = Clip {
            id: new_clip_id(now),
            is_secret: is_secret.unwrap_or_else(|| looks_secret(&text)),
            label: label.trim().to_owned(),
            text,
            saved_at: now.timestamp(),
        };
        let id = clip.id.clone();
        self.notice = Some((StatusTone::Success, format!("Saved “{}”.", clip.label)));
        if let Some(worker) = &self.worker {
            worker.put(clip.clone());
        }
        self.clips.insert(0, clip);
        id
    }

    fn save_draft(&mut self) {
        let text = std::mem::take(&mut self.draft_text);
        let label = std::mem::take(&mut self.draft_label);
        self.add_clip(text, Some(label), Some(self.is_draft_secret));
        self.is_draft_secret = false;
        self.has_chosen_secrecy = false;
    }

    fn start_edit(&mut self, id: &str) {
        let Some(clip) = self.clips.iter().find(|clip| clip.id == id) else {
            return;
        };
        self.deleting = None;
        self.editing = Some(LabelEdit {
            id: clip.id.clone(),
            label: clip.label.clone(),
            is_secret: clip.is_secret,
        });
    }

    fn finish_edit(&mut self) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        let Some(clip) = self.clips.iter_mut().find(|clip| clip.id == edit.id) else {
            return;
        };
        let label = edit.label.trim();
        if !label.is_empty() {
            label.clone_into(&mut clip.label);
        }
        clip.is_secret = edit.is_secret;
        if let Some(worker) = &self.worker {
            worker.put(clip.clone());
        }
    }

    /// Removes the clip and returns its label.
    fn delete_clip(&mut self, id: &str) -> Option<String> {
        self.deleting = None;
        let position = self.clips.iter().position(|clip| clip.id == id)?;
        let clip = self.clips.remove(position);
        self.revealed.remove(id);
        if let Some(worker) = &self.worker {
            worker.delete(clip.id);
        }
        Some(clip.label)
    }

    /// The clip stays until the vault has saved it, so cancelling there loses nothing.
    fn move_to_vault(&self, ctx: &egui::Context, id: &str) {
        let Some(clip) = self.clips.iter().find(|clip| clip.id == id) else {
            return;
        };
        send_clip_to_vault(
            ctx,
            ClipForVault {
                clip_id: clip.id.clone(),
                label: clip.label.clone(),
                text: clip.text.clone(),
            },
        );
    }

    fn delete_moved_clips(&mut self, ctx: &egui::Context) {
        for id in take_moved_clips(ctx) {
            if let Some(label) = self.delete_clip(&id) {
                self.notice = Some((
                    StatusTone::Success,
                    format!("Moved “{label}” to the vault and deleted it here."),
                ));
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, action: RowAction) {
        match action {
            RowAction::ToggleReveal(id) => {
                if !self.revealed.remove(&id) {
                    self.revealed.insert(id);
                }
            }
            RowAction::StartEdit(id) => self.start_edit(&id),
            RowAction::SaveEdit => self.finish_edit(),
            RowAction::CancelEdit => self.editing = None,
            RowAction::AskDelete(id) => {
                self.editing = None;
                self.deleting = Some(id);
            }
            RowAction::ConfirmDelete(id) => {
                if let Some(label) = self.delete_clip(&id) {
                    self.notice = Some((StatusTone::Neutral, format!("Deleted “{label}”.")));
                }
            }
            RowAction::CancelDelete => self.deleting = None,
            RowAction::MoveToVault(id) => self.move_to_vault(ctx, &id),
        }
    }

    fn show_save_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Save a clip");
            ui.add_space(4.0);
            let save_clipboard = primary_button(ui, "Save clipboard");
            if ui
                .add_sized([ui.available_width(), BUTTON_HEIGHT], save_clipboard)
                .on_hover_text("Save the text on the clipboard now")
                .clicked()
            {
                match read_clipboard_text() {
                    Ok(text) => {
                        self.add_clip(text, None, None);
                    }
                    Err(message) => self.notice = Some((StatusTone::Warning, message)),
                }
            }
            ui.label(
                egui::RichText::new(format!(
                    "Or press {} in any app to save what you just copied.",
                    save_shortcut_label(ui.ctx())
                ))
                .size(12.0)
                .color(palette.text_faint),
            );
            ui.add_space(8.0);
            self.show_draft_form(ui);
            self.show_notices(ui);
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Kept on this device, readable only by your user account, but not \
                     encrypted. Put passwords in the Vault.",
                )
                .size(12.0)
                .color(palette.text_faint),
            );
        });
    }

    fn show_draft_form(&mut self, ui: &mut egui::Ui) {
        let label = show_row_label(ui, "Or paste it here");
        let text_response = ui
            .add(
                egui::TextEdit::multiline(&mut self.draft_text)
                    .id_salt("saved_clips_draft")
                    .font(egui::TextStyle::Monospace)
                    .hint_text("A token, link or note")
                    .desired_rows(DRAFT_ROWS)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
        if text_response.changed() && !self.has_chosen_secrecy {
            self.is_draft_secret = looks_secret(&self.draft_text);
        }
        let label = show_row_label(ui, "Label");
        let suggestion = suggest_label(&self.draft_text);
        let hint = if suggestion.is_empty() {
            "Staging DB password".to_owned()
        } else {
            suggestion
        };
        let _ = ui
            .add_sized(
                [ui.available_width(), FIELD_HEIGHT],
                egui::TextEdit::singleline(&mut self.draft_label)
                    .align(egui::Align2::LEFT_CENTER)
                    .id_salt("saved_clips_label")
                    .hint_text(hint)
                    .align(egui::Align2::LEFT_CENTER),
            )
            .labelled_by(label.id);
        if show_switch(ui, &mut self.is_draft_secret, "Hide as secret") {
            self.has_chosen_secrecy = true;
        }
        ui.add_space(4.0);
        let has_text = !self.draft_text.trim().is_empty();
        let save = egui::Button::new("Save");
        if ui
            .add_enabled(has_text, save)
            .on_disabled_hover_text("Paste or type something first")
            .clicked()
        {
            self.save_draft();
        }
    }

    fn show_notices(&self, ui: &mut egui::Ui) {
        if let LoadState::Failed(message) = &self.load_state {
            show_status(ui, StatusTone::Error, message);
        }
        if let Some((tone, message)) = &self.notice {
            show_status(ui, *tone, message);
        }
    }

    fn show_list_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let now = self.clock.now();
        let mut action = None;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "Saved clips");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let count = self.clips.len();
                    let noun = if count == 1 { "clip" } else { "clips" };
                    ui.label(
                        egui::RichText::new(format!("{count} {noun}"))
                            .size(12.5)
                            .color(palette.text_weak),
                    );
                });
            });
            ui.add_space(8.0);
            let label = show_row_label(ui, "Search");
            let _ = ui
                .add_sized(
                    [ui.available_width(), FIELD_HEIGHT],
                    egui::TextEdit::singleline(&mut self.query)
                        .align(egui::Align2::LEFT_CENTER)
                        .id_salt("saved_clips_search")
                        .hint_text("Labels, links and notes (not secrets)")
                        .align(egui::Align2::LEFT_CENTER),
                )
                .labelled_by(label.id);
            ui.add_space(6.0);
            action = self.show_clip_rows(ui, now);
        });
        if let Some(action) = action {
            self.apply(ui.ctx(), action);
        }
    }

    fn show_clip_rows(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) -> Option<RowAction> {
        if matches!(self.load_state, LoadState::Loading) && self.clips.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak("Opening saved clips…");
            });
            return None;
        }
        if self.clips.is_empty() {
            ui.weak("Nothing saved yet. Copy something, then press Save clipboard.");
            return None;
        }
        let mut action = None;
        let mut shown = 0;
        for clip in &self.clips {
            if !matches_query(&clip.label, &clip.text, clip.is_secret, &self.query) {
                continue;
            }
            shown += 1;
            let row = ClipRow {
                clip,
                is_revealed: self.revealed.contains(&clip.id),
                is_deleting: self.deleting.as_deref() == Some(clip.id.as_str()),
                now,
            };
            let edit = self.editing.as_mut().filter(|edit| edit.id == clip.id);
            action = show_clip_row(ui, &row, edit).or(action);
        }
        if shown == 0 {
            ui.weak("No saved clip matches that search.");
        }
        action
    }
}

impl Tool for SavedClips {
    fn background(&mut self, ctx: &egui::Context) {
        self.handle_replies();
        self.delete_moved_clips(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        self.start_worker(ui.ctx());
        self.handle_replies();
        self.handle_captures(ui.ctx());
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let form_width = ((ui.available_width() - CARD_GAP) * FORM_SHARE).max(MIN_FORM_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(form_width, height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("saved_clips_form")
                    .show(ui, |ui| {
                        ui.vertical(|ui| self.show_save_card(ui));
                    });
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("saved_clips_list")
                    .show(ui, |ui| {
                        ui.vertical(|ui| self.show_list_card(ui));
                    });
            });
        });
    }
}

struct ClipRow<'a> {
    clip: &'a Clip,
    is_revealed: bool,
    is_deleting: bool,
    now: DateTime<Utc>,
}

/// A divider, the label with its kind and age, the buttons, then the text (or a mask).
fn show_clip_row(
    ui: &mut egui::Ui,
    row: &ClipRow<'_>,
    edit: Option<&mut LabelEdit>,
) -> Option<RowAction> {
    let palette = Palette::of(ui);
    let clip = row.clip;
    ui.separator();
    ui.add_space(4.0);
    if let Some(edit) = edit {
        return show_label_editor(ui, edit);
    }
    let mut action = None;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(&clip.label)
                .strong()
                .color(palette.text_strong),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            action = if row.is_deleting {
                show_delete_confirmation(ui, clip)
            } else {
                show_row_buttons(ui, row)
            };
        });
    });
    let kind = if clip.is_secret {
        ClipKind::Secret
    } else {
        classify_clip(&clip.text)
    };
    ui.label(
        egui::RichText::new(format!(
            "{} · saved {}",
            kind.label(),
            describe_relative(saved_time(clip.saved_at), row.now)
        ))
        .size(12.0)
        .color(palette.text_faint),
    );
    show_clip_text(ui, clip, row.is_revealed);
    ui.add_space(6.0);
    action
}

fn show_row_buttons(ui: &mut egui::Ui, row: &ClipRow<'_>) -> Option<RowAction> {
    let clip = row.clip;
    let mut action = None;
    if show_small_button(ui, "Delete", &format!("Delete {}", clip.label), true).clicked() {
        action = Some(RowAction::AskDelete(clip.id.clone()));
    }
    if show_small_button(ui, "Rename", &format!("Rename {}", clip.label), true).clicked() {
        action = Some(RowAction::StartEdit(clip.id.clone()));
    }
    let move_hint = format!("Move {} to the Vault", clip.label);
    if show_small_button(ui, "Move to Vault", &move_hint, true).clicked() {
        action = Some(RowAction::MoveToVault(clip.id.clone()));
    }
    if clip.is_secret {
        let (icon, verb) = if row.is_revealed {
            (icons::EYE_SLASH, "Hide")
        } else {
            (icons::EYE, "Show")
        };
        if show_icon_button(ui, icon, &format!("{verb} {}", clip.label)).clicked() {
            action = Some(RowAction::ToggleReveal(clip.id.clone()));
        }
    }
    show_copy_text_button(ui, &format!("Copy {}", clip.label), &clip.text);
    action
}

fn show_delete_confirmation(ui: &mut egui::Ui, clip: &Clip) -> Option<RowAction> {
    let mut action = None;
    if show_small_button(ui, "Cancel", "Keep it", true).clicked() {
        action = Some(RowAction::CancelDelete);
    }
    if show_small_button(
        ui,
        "Delete",
        &format!("Delete {} for good", clip.label),
        true,
    )
    .clicked()
    {
        action = Some(RowAction::ConfirmDelete(clip.id.clone()));
    }
    ui.label(egui::RichText::new("Delete for good?").color(Palette::of(ui).error));
    action
}

fn show_label_editor(ui: &mut egui::Ui, edit: &mut LabelEdit) -> Option<RowAction> {
    let mut action = None;
    let label = show_row_label(ui, "Rename");
    let response = ui
        .add_sized(
            [ui.available_width(), FIELD_HEIGHT],
            egui::TextEdit::singleline(&mut edit.label)
                .align(egui::Align2::LEFT_CENTER)
                .id_salt(("saved_clips_rename", &edit.id))
                .align(egui::Align2::LEFT_CENTER),
        )
        .labelled_by(label.id);
    if !response.has_focus() && !response.lost_focus() && edit.label.is_empty() {
        response.request_focus();
    }
    if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        action = Some(RowAction::SaveEdit);
    }
    show_switch(ui, &mut edit.is_secret, "Hide as secret");
    ui.horizontal(|ui| {
        if ui.add(primary_button(ui, "Done")).clicked() {
            action = Some(RowAction::SaveEdit);
        }
        if ui.button("Cancel").clicked() {
            action = Some(RowAction::CancelEdit);
        }
    });
    ui.add_space(6.0);
    action
}

/// Open text shows its first lines; a secret shows a mask until revealed.
fn show_clip_text(ui: &mut egui::Ui, clip: &Clip, is_revealed: bool) {
    let palette = Palette::of(ui);
    let font = mono_font(13.0, Weight::Regular);
    if clip.is_secret && !is_revealed {
        ui.label(
            egui::RichText::new(MASK)
                .font(font)
                .color(palette.text_weak),
        );
        return;
    }
    let text = egui::RichText::new(&clip.text)
        .font(font)
        .color(palette.text);
    if is_revealed {
        ui.add(egui::Label::new(text).selectable(true).wrap());
        return;
    }
    ui.add(egui::Label::new(text).truncate());
}

fn saved_time(seconds: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(seconds, 0).unwrap_or_default()
}

/// Sorts by time, with random bits so two clips saved in one millisecond stay apart.
fn new_clip_id(now: DateTime<Utc>) -> String {
    format!(
        "{:013x}-{:08x}",
        now.timestamp_millis(),
        rand::random::<u32>()
    )
}

#[cfg(test)]
impl SavedClips {
    fn with_vault(clock: Clock, vault: Box<dyn ClipVault>) -> Self {
        Self::new(clock, vault)
    }

    fn is_loading(&self) -> bool {
        matches!(self.load_state, LoadState::Loading)
    }
}
