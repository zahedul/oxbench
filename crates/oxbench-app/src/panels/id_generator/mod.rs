//! UUID / ULID: generate IDs of any version on the left; inspect a pasted ID on the right.

#[cfg(test)]
mod tests;

use crate::backend::CoreResult;
use crate::backend::epoch::{describe_relative, format_iso8601, format_readable};
use crate::backend::id::{
    IdDetails, IdFormat, IdKind, MAX_ID_COUNT, NameInput, Namespace, generate_ids, inspect_id,
};
use eframe::egui;

use crate::backend::cached::Cached;
use crate::backend::clock::Clock;
use crate::components::card::card_frame;
use crate::components::chip::show_switch;
use crate::components::copy_button::show_copy_button;
use crate::components::copy_rows::show_copy_rows;
use crate::components::form::show_row_label;
use crate::components::icon_button::primary_button;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::value_list::{ValueRow, show_value_list};
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::palette::Palette;

const MIN_BODY_HEIGHT: f32 = 160.0;
const DEFAULT_COUNT: usize = 5;
const CARD_GAP: f32 = 16.0;
const OPTIONS_SHARE: f32 = 0.36;
const MIN_OPTIONS_WIDTH: f32 = 300.0;
const FIELD_HEIGHT: f32 = 40.0;
const BUTTON_HEIGHT: f32 = 40.0;
/// The card's title, Copy all and the inspector below, so the rows can fill the rest.
const LIST_CHROME_HEIGHT: f32 = 420.0;
const MIN_LIST_HEIGHT: f32 = 160.0;

/// Everything that decides the generated IDs; a change regenerates them.
#[derive(Clone, PartialEq)]
struct GenerateKey {
    kind: IdKind,
    count: usize,
    format: IdFormat,
    namespace: Namespace,
    custom_namespace: String,
    name: String,
}

pub struct IdGenerator {
    clock: Clock,
    kind: IdKind,
    count: usize,
    format: IdFormat,
    namespace: Namespace,
    custom_namespace: String,
    name: String,
    generated: Option<Cached<GenerateKey, CoreResult<Vec<String>>>>,
    inspect_input: String,
}

impl Default for IdGenerator {
    fn default() -> Self {
        Self::new(Clock::System)
    }
}

impl IdGenerator {
    pub fn new(clock: Clock) -> Self {
        Self {
            clock,
            kind: IdKind::default(),
            count: DEFAULT_COUNT,
            format: IdFormat::default(),
            namespace: Namespace::default(),
            custom_namespace: String::new(),
            name: String::new(),
            generated: None,
            inspect_input: String::new(),
        }
    }

    fn refresh_generated(&mut self) {
        let key = GenerateKey {
            kind: self.kind,
            count: self.count,
            format: self.format,
            namespace: self.namespace,
            custom_namespace: self.custom_namespace.clone(),
            name: self.name.clone(),
        };
        Cached::refresh(&mut self.generated, key, |key| {
            let name = NameInput {
                namespace: key.namespace,
                custom_namespace: &key.custom_namespace,
                name: &key.name,
            };
            generate_ids(key.kind, key.count, key.format, &name)
        });
    }

    fn generated_text(&self) -> String {
        match self.generated.as_ref().map(|cached| &cached.value) {
            Some(Ok(ids)) => ids.join("\n"),
            _ => String::new(),
        }
    }

    /// ULIDs are conventionally uppercase and UUIDs lowercase, so switching kinds follows suit.
    fn change_kind(&mut self, previous: IdKind) {
        if previous.is_ulid() != self.kind.is_ulid() {
            self.format.is_uppercase = self.kind.is_ulid();
        }
    }

    fn show_options_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let mut is_generate_clicked = false;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Options");
            ui.add_space(2.0);
            let previous = self.kind;
            let mut family = IdFamily::of(self.kind);
            show_view_tabs(
                ui,
                &mut family,
                &[(IdFamily::Uuid, "UUID"), (IdFamily::Ulid, "ULID")],
            );
            if family != IdFamily::of(self.kind) {
                self.kind = family.default_kind();
            }
            if family == IdFamily::Uuid {
                self.show_version_combo(ui);
            }
            if self.kind != previous {
                self.change_kind(previous);
            }
            if self.kind.is_name_based() {
                self.show_name_fields(ui);
            }
            if !self.kind.is_deterministic() {
                show_count_field(ui, &mut self.count);
            }
            ui.add_space(2.0);
            show_switch(ui, &mut self.format.is_uppercase, "Uppercase");
            if !self.kind.is_ulid() {
                let mut is_without_hyphens = !self.format.has_hyphens;
                if show_switch(ui, &mut is_without_hyphens, "Remove hyphens") {
                    self.format.has_hyphens = !is_without_hyphens;
                }
                show_switch(ui, &mut self.format.has_braces, "Wrap in braces");
            }
            ui.add_space(6.0);
            if self.kind.is_deterministic() {
                ui.label(
                    egui::RichText::new(describe_fixed(self.kind))
                        .size(12.5)
                        .color(palette.text_weak),
                );
                return;
            }
            let button = primary_button(ui, "Generate");
            is_generate_clicked = ui
                .add_sized([ui.available_width(), BUTTON_HEIGHT], button)
                .on_hover_text("Make new IDs with these options")
                .clicked();
        });
        if is_generate_clicked {
            self.generated = None;
            self.refresh_generated();
        }
    }

    fn show_version_combo(&mut self, ui: &mut egui::Ui) {
        let label = show_row_label(ui, "Version");
        let combo = egui::ComboBox::from_id_salt("id_version")
            .width(ui.available_width())
            .selected_text(version_label(self.kind))
            .show_ui(ui, |ui| {
                for kind in IdKind::ALL.into_iter().filter(|kind| !kind.is_ulid()) {
                    ui.selectable_value(&mut self.kind, kind, version_label(kind));
                }
            });
        let _ = combo.response.labelled_by(label.id);
    }

    fn show_name_fields(&mut self, ui: &mut egui::Ui) {
        let label = show_row_label(ui, "Namespace");
        let combo = egui::ComboBox::from_id_salt("id_namespace")
            .width(ui.available_width())
            .selected_text(self.namespace.label())
            .show_ui(ui, |ui| {
                for namespace in Namespace::ALL {
                    ui.selectable_value(&mut self.namespace, namespace, namespace.label());
                }
            });
        let _ = combo.response.labelled_by(label.id);
        if self.namespace == Namespace::Custom {
            show_text_field(
                ui,
                "Namespace UUID",
                &mut self.custom_namespace,
                "6ba7b810-9dad-11d1-80b4-00c04fd430c8",
            );
        }
        show_text_field(ui, "Name", &mut self.name, "example.com");
    }

    fn show_generated_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let text = self.generated_text();
        let max_list_height = (ui.available_height() - LIST_CHROME_HEIGHT).max(MIN_LIST_HEIGHT);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let count = match self.generated.as_ref().map(|cached| &cached.value) {
                Some(Ok(ids)) => ids.len(),
                _ => 0,
            };
            ui.horizontal(|ui| {
                show_section_title(ui, "Generated");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let noun = if count == 1 {
                        "identifier"
                    } else {
                        "identifiers"
                    };
                    ui.label(
                        egui::RichText::new(format!("{count} {noun}"))
                            .size(12.5)
                            .color(palette.text_weak),
                    );
                });
            });
            ui.add_space(8.0);
            match self.generated.as_ref().map(|cached| &cached.value) {
                Some(Ok(ids)) => {
                    ui.scope(|ui| show_copy_rows(ui, "id_rows", ids, "Copy ID", max_list_height));
                }
                Some(Err(error)) => show_status(ui, StatusTone::Error, &error.to_string()),
                None => {}
            }
            ui.add_space(10.0);
            show_copy_button(ui, "Copy all", &text);
            if self.kind.is_name_based() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("The same namespace and name always give the same UUID.")
                        .size(12.0)
                        .color(palette.text_faint),
                );
            }
        });
    }

    /// Inspects what was pasted, or the first generated ID when nothing was.
    fn show_inspector_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let now = self.clock.now();
        let first_generated = self.generated_text().lines().next().map(str::to_owned);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, "Inspector");
            ui.add_space(8.0);
            let label = show_row_label(ui, "Paste an ID to inspect");
            let _ = ui
                .add_sized(
                    [ui.available_width(), FIELD_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inspect_input)
                        .align(egui::Align2::LEFT_CENTER)
                        .id_salt("id_inspect")
                        .font(egui::TextStyle::Monospace)
                        .hint_text("A UUID or ULID; empty shows the first one above")
                        .align(egui::Align2::LEFT_CENTER),
                )
                .labelled_by(label.id);
            ui.add_space(8.0);
            let inspected = if self.inspect_input.trim().is_empty() {
                first_generated
            } else {
                Some(self.inspect_input.clone())
            };
            let Some(inspected) = inspected else {
                ui.weak("Shows the version, embedded time and both spellings of an ID.");
                return;
            };
            match inspect_id(&inspected) {
                Ok(details) => show_details(ui, &inspected, &details, now),
                Err(error) => show_status(ui, StatusTone::Error, &error.to_string()),
            }
        });
    }
}

impl Tool for IdGenerator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.refresh_generated();
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let options_width =
            ((ui.available_width() - CARD_GAP) * OPTIONS_SHARE).max(MIN_OPTIONS_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(options_width, height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("id_options_pane")
                    .show(ui, |ui| {
                        ui.vertical(|ui| self.show_options_card(ui));
                    });
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("id_result_pane")
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = CARD_GAP;
                            self.show_generated_card(ui);
                            self.show_inspector_card(ui);
                        });
                    });
            });
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IdFamily {
    Uuid,
    Ulid,
}

impl IdFamily {
    const fn of(kind: IdKind) -> Self {
        if kind.is_ulid() {
            IdFamily::Ulid
        } else {
            IdFamily::Uuid
        }
    }

    const fn default_kind(self) -> IdKind {
        match self {
            IdFamily::Uuid => IdKind::UuidV4,
            IdFamily::Ulid => IdKind::Ulid,
        }
    }
}

fn version_label(kind: IdKind) -> &'static str {
    let label = kind.label();
    label.strip_prefix("UUID ").unwrap_or(label)
}

const fn describe_fixed(kind: IdKind) -> &'static str {
    if kind.is_name_based() {
        "Name-based UUIDs come from their inputs, so there is nothing to regenerate."
    } else {
        "This UUID is always the same, so there is nothing to regenerate."
    }
}

fn show_count_field(ui: &mut egui::Ui, count: &mut usize) {
    let label = show_row_label(ui, "Count");
    let _ = ui
        .add_sized(
            [ui.available_width(), FIELD_HEIGHT],
            egui::DragValue::new(count).range(1..=MAX_ID_COUNT),
        )
        .labelled_by(label.id);
}

fn show_text_field(ui: &mut egui::Ui, label: &str, text: &mut String, hint: &str) {
    let label_response = show_row_label(ui, label);
    let _ = ui
        .add_sized(
            [ui.available_width(), FIELD_HEIGHT],
            egui::TextEdit::singleline(text)
                .align(egui::Align2::LEFT_CENTER)
                .id_salt(label)
                .font(egui::TextStyle::Monospace)
                .hint_text(hint)
                .align(egui::Align2::LEFT_CENTER),
        )
        .labelled_by(label_response.id);
}

fn show_details(
    ui: &mut egui::Ui,
    inspected: &str,
    details: &IdDetails,
    now: crate::backend::epoch::DateTime<crate::backend::epoch::Utc>,
) {
    show_tone_pill(ui, &details.description, PillTone::Success);
    ui.add_space(8.0);
    let mut rows = vec![ValueRow::new("Inspecting", inspected.trim()).without_copy()];
    rows.push(ValueRow::new("UUID", &details.uuid));
    rows.push(ValueRow::new("ULID", &details.ulid));
    if let Some(time) = details.time {
        let readable = format!(
            "{} ({})",
            format_readable(time.fixed_offset()),
            describe_relative(time, now)
        );
        rows.push(
            ValueRow::new("Timestamp", readable).copying(&format_iso8601(time.fixed_offset())),
        );
    }
    if let Some(node) = &details.node {
        rows.push(ValueRow::new("Node", node));
    }
    if let Some(variant) = details.variant {
        rows.push(ValueRow::new("Variant", variant).without_copy());
    }
    show_value_list(ui, &rows);
}
