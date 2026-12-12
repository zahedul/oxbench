//! Adding or editing an item: its type, name, fields (any of which can be secret), tags and
//! notes.

use eframe::egui;

use crate::backend::vault::entries::{Entry, EntryKind, Field};
use crate::components::chip::{show_bare_switch, show_chip};
use crate::components::icon_button::{primary_button, show_small_button};
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const LABEL_WIDTH: f32 = 130.0;

pub struct Draft {
    pub(super) entry: Entry,
    pub(super) tags_text: String,
    is_new: bool,
    is_revealed: bool,
    is_confirming_delete: bool,
}

pub enum EditorAction {
    Save(Entry),
    Delete(String),
    Cancel,
}

impl Draft {
    pub fn new_entry(kind: EntryKind) -> Self {
        let now = chrono::Utc::now().timestamp();
        Self {
            entry: Entry::new(ulid::Ulid::generate().to_string(), kind, String::new(), now),
            tags_text: String::new(),
            is_new: true,
            is_revealed: false,
            is_confirming_delete: false,
        }
    }

    pub fn editing(entry: &Entry) -> Self {
        Self {
            tags_text: entry.tags.join(", "),
            entry: entry.clone(),
            is_new: false,
            is_revealed: false,
            is_confirming_delete: false,
        }
    }

    pub const fn is_new(&self) -> bool {
        self.is_new
    }

    /// Switches a new item's type, starting from that type's fields unless some are filled in.
    fn change_kind(&mut self, kind: EntryKind) {
        let has_values = self
            .entry
            .fields
            .iter()
            .any(|field| !field.value.is_empty());
        let fresh = Entry::new(
            self.entry.id.clone(),
            kind,
            self.entry.name.clone(),
            self.entry.created_at,
        );
        self.entry.kind = kind;
        if !has_values {
            self.entry.fields.clone_from(&fresh.fields);
        }
    }

    fn finished(&self) -> Entry {
        let mut entry = self.entry.clone();
        entry.name = entry.name.trim().to_owned();
        entry.tags = parse_tags(&self.tags_text);
        entry
            .fields
            .retain(|field| !field.label.trim().is_empty() || !field.value.is_empty());
        let now = chrono::Utc::now().timestamp();
        entry.updated_at = now;
        if self.is_new {
            entry.created_at = now;
            entry.last_used_at = now;
        }
        entry
    }
}

/// Lower-case tags from "prod, Staging  shared".
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = text
        .split([',', ' '])
        .map(|tag| tag.trim().to_lowercase())
        .filter(|tag| !tag.is_empty())
        .collect();
    tags.dedup();
    tags
}

pub fn show_editor(ui: &mut egui::Ui, draft: &mut Draft) -> Option<EditorAction> {
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("vault_editor_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            if draft.is_new {
                let _ = show_caps_label(ui, "Type");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                    for kind in EntryKind::ALL {
                        if show_chip(ui, kind.singular(), draft.entry.kind == kind).clicked() {
                            draft.change_kind(kind);
                        }
                    }
                });
                ui.add_space(12.0);
            }
            let label = show_caps_label(ui, "Name");
            ui.add(
                egui::TextEdit::singleline(&mut draft.entry.name)
                    .id_salt("vault_item_name")
                    .hint_text("Postgres, production")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label);
            ui.add_space(12.0);
            show_field_rows(ui, draft);
            ui.add_space(12.0);
            let label = show_caps_label(ui, "Tags");
            ui.add(
                egui::TextEdit::singleline(&mut draft.tags_text)
                    .id_salt("vault_item_tags")
                    .hint_text("prod, staging, personal")
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label);
            ui.add_space(12.0);
            let label = show_caps_label(ui, "Notes");
            ui.add(
                egui::TextEdit::multiline(&mut draft.entry.notes)
                    .id_salt("vault_item_notes")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label);
            ui.add_space(16.0);
            action = show_buttons(ui, draft);
        });
    action
}

fn show_field_rows(ui: &mut egui::Ui, draft: &mut Draft) {
    ui.horizontal(|ui| {
        let _ = show_caps_label(ui, "Fields");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let caption = if draft.is_revealed {
                "Hide secrets"
            } else {
                "Show secrets"
            };
            if show_small_button(ui, caption, caption, true).clicked() {
                draft.is_revealed = !draft.is_revealed;
            }
        });
    });
    ui.add_space(4.0);
    let mut removed = None;
    let is_multiline_kind = matches!(draft.entry.kind, EntryKind::EnvFile | EntryKind::SecureNote);
    for (index, field) in draft.entry.fields.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut field.label)
                    .id_salt(("vault_field_label", index))
                    .hint_text("Label")
                    .desired_width(LABEL_WIDTH),
            );
            let value_width = (ui.available_width() - 90.0).max(80.0);
            let is_multiline = is_multiline_kind || field.label.eq_ignore_ascii_case("private key");
            let is_masked = field.is_secret && !draft.is_revealed;
            let value = if is_multiline && !is_masked {
                egui::TextEdit::multiline(&mut field.value).desired_rows(4)
            } else {
                egui::TextEdit::singleline(&mut field.value).password(is_masked)
            };
            ui.add(
                value
                    .id_salt(("vault_field_value", index))
                    .font(egui::TextStyle::Monospace)
                    .hint_text("Value")
                    .desired_width(value_width),
            );
            show_bare_switch(
                ui,
                &mut field.is_secret,
                &format!("{} is secret", field.label),
            );
            if show_small_button(ui, "×", &format!("Remove {}", field.label), true).clicked() {
                removed = Some(index);
            }
        });
        ui.add_space(4.0);
    }
    if let Some(index) = removed {
        draft.entry.fields.remove(index);
    }
    if show_small_button(ui, "+ Add field", "Add a field", true).clicked() {
        draft.entry.fields.push(Field {
            label: String::new(),
            value: String::new(),
            is_secret: false,
        });
    }
    ui.weak("The switch marks a field secret: hidden until shown, and left out of search.");
}

fn show_buttons(ui: &mut egui::Ui, draft: &mut Draft) -> Option<EditorAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        let can_save = !draft.entry.name.trim().is_empty();
        if ui
            .add_enabled(can_save, primary_button(ui, "Save"))
            .on_disabled_hover_text("Give the item a name first")
            .clicked()
        {
            action = Some(EditorAction::Save(draft.finished()));
        }
        if ui.button("Cancel").clicked() {
            action = Some(EditorAction::Cancel);
        }
        if draft.is_new {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let caption = if draft.is_confirming_delete {
                "Delete for good?"
            } else {
                "Delete"
            };
            let palette = Palette::of(ui);
            let button = egui::Button::new(egui::RichText::new(caption).color(palette.error));
            if ui.add(button).clicked() {
                if draft.is_confirming_delete {
                    action = Some(EditorAction::Delete(draft.entry.id.clone()));
                } else {
                    draft.is_confirming_delete = true;
                }
            }
        });
    });
    action
}

/// A caps label over an input. Returns its id, so the input can be named after it.
fn show_caps_label(ui: &mut egui::Ui, text: &str) -> egui::Id {
    let label = ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(mono_font(11.0, Weight::Medium))
            .color(Palette::of(ui).text_weak),
    );
    ui.add_space(2.0);
    label.id
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_split_trimmed_and_lower_cased() {
        assert_eq!(
            parse_tags(" Prod, staging  shared,"),
            ["prod", "staging", "shared"]
        );
    }
}
