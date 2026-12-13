//! JSON Viewer: input on the left; formatted text, tree, `JSONPath` query or schema check on the right.

mod query;
mod schema;
mod tree;

#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::{Duration, Instant};

use crate::backend::json::{
    FormatOptions, Indent, Value, format_minified, format_pretty, measure_json, parse_json,
};
use crate::backend::{CoreError, CoreResult};
use eframe::egui;

use crate::components::code_editor::show_json_editor;
use crate::components::copy_button::show_copy_text_button;
use crate::components::icon_button::primary_button;
use crate::components::panel_card::{BodyPadding, show_panel_card};
use crate::components::pill::show_state_pill;
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::view_tabs::{show_small_tab, show_small_tabs};
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;
use query::QueryPanel;
use schema::SchemaPanel;
use tree::TreeView;

const SAMPLE_JSON: &str = r#"{
  "id": 42,
  "name": "Ada Lovelace",
  "email": "ada@example.com",
  "active": true,
  "roles": ["admin", "editor"],
  "address": { "city": "London", "postcode": "W1" },
  "orders": [
    { "id": 1, "total": 19.99, "items": 2 },
    { "id": 2, "total": 120.50, "items": 7 }
  ],
  "manager": null
}"#;

const PANE_GAP: f32 = 16.0;
const FOOTER_HEIGHT: f32 = 20.0;
const MIN_WIDTH_FOR_OUTPUT_TITLE: f32 = 400.0;
const MIN_BODY_HEIGHT: f32 = 160.0;
const FORMAT_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Enter);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum JsonView {
    #[default]
    Text,
    Tree,
    Query,
    Schema,
}

impl JsonView {
    const ALL: [JsonView; 4] = [
        JsonView::Text,
        JsonView::Tree,
        JsonView::Query,
        JsonView::Schema,
    ];

    const fn label(self) -> &'static str {
        match self {
            JsonView::Text => "Raw",
            JsonView::Tree => "Tree",
            JsonView::Query => "Query",
            JsonView::Schema => "Schema",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum OutputStyle {
    #[default]
    Pretty,
    Minified,
}

pub struct JsonViewer {
    input: String,
    view: JsonView,
    format_options: FormatOptions,
    output_style: OutputStyle,
    /// `None` while the input is blank.
    document: Option<CoreResult<Value>>,
    /// Bumped on every re-parse, so the views know when their cached results are stale.
    document_revision: u64,
    output: CoreResult<String>,
    is_input_changed: bool,
    parse_time: Duration,
    file_error: Option<String>,
    tree: TreeView,
    query: QueryPanel,
    schema: SchemaPanel,
}

impl Default for JsonViewer {
    fn default() -> Self {
        Self {
            input: String::new(),
            view: JsonView::default(),
            format_options: FormatOptions::default(),
            output_style: OutputStyle::default(),
            document: None,
            document_revision: 0,
            output: Ok(String::new()),
            is_input_changed: false,
            parse_time: Duration::ZERO,
            file_error: None,
            tree: TreeView::default(),
            query: QueryPanel::default(),
            schema: SchemaPanel::default(),
        }
    }
}

impl JsonViewer {
    fn reparse_if_changed(&mut self) {
        if !self.is_input_changed {
            return;
        }
        self.is_input_changed = false;
        self.document_revision += 1;
        let started = Instant::now();
        self.document = if self.input.trim().is_empty() {
            None
        } else {
            Some(parse_json(&self.input))
        };
        self.parse_time = started.elapsed();
        self.reformat_output();
    }

    fn reformat_output(&mut self) {
        self.output = match &self.document {
            Some(Ok(value)) => self.format_value(value, self.output_style),
            Some(Err(_)) | None => Ok(String::new()),
        };
    }

    fn format_value(&self, value: &Value, style: OutputStyle) -> CoreResult<String> {
        match style {
            OutputStyle::Pretty => format_pretty(value, self.format_options),
            OutputStyle::Minified => format_minified(value, self.format_options.should_sort_keys),
        }
    }

    fn replace_input(&mut self, style: OutputStyle) {
        let Some(Ok(value)) = &self.document else {
            return;
        };
        let Ok(text) = self.format_value(value, style) else {
            return;
        };
        self.input = text;
        self.is_input_changed = true;
    }

    fn valid_document(&self) -> Option<&Value> {
        match &self.document {
            Some(Ok(value)) => Some(value),
            Some(Err(_)) | None => None,
        }
    }

    fn replace_input_text(&mut self, text: String) {
        self.input = text;
        self.file_error = None;
        self.is_input_changed = true;
    }

    fn open_file(&mut self, path: &Path) {
        let file_name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        match std::fs::read_to_string(path) {
            Ok(text) => self.replace_input_text(text),
            Err(error) => self.file_error = Some(format!("Couldn't open {file_name}: {error}.")),
        }
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        let options_before = (self.format_options, self.output_style);
        let has_valid_document = self.valid_document().is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let format = primary_button(ui, "Format");
            if ui
                .add_enabled(has_valid_document, format)
                .on_hover_text("Rewrite the input pretty-printed")
                .clicked()
            {
                self.replace_input(OutputStyle::Pretty);
            }
            if ui
                .add_enabled(has_valid_document, egui::Button::new("Minify"))
                .on_hover_text("Rewrite the input on one line")
                .clicked()
            {
                self.replace_input(OutputStyle::Minified);
            }
            let sort_keys = &mut self.format_options.should_sort_keys;
            if ui
                .add(egui::Button::new("Sort keys").selected(*sort_keys))
                .on_hover_text("Order object keys alphabetically when formatting")
                .clicked()
            {
                *sort_keys = !*sort_keys;
            }
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);
            self.show_indent_choice(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.show_validity_pill(ui);
                ui.add_space(6.0);
                self.show_input_actions(ui);
            });
        });
        if options_before != (self.format_options, self.output_style) {
            self.reformat_output();
        }
    }

    fn show_indent_choice(&mut self, ui: &mut egui::Ui) {
        let indent_label = ui.label(egui::RichText::new("Indent").color(Palette::of(ui).text_weak));
        let indent_combo = egui::ComboBox::from_id_salt("json_indent")
            .selected_text(self.format_options.indent.label())
            .show_ui(ui, |ui| {
                for indent in Indent::ALL {
                    ui.selectable_value(&mut self.format_options.indent, indent, indent.label());
                }
            });
        // Names the dropdown for screen readers, since its visible label sits beside it.
        let _ = indent_combo.response.labelled_by(indent_label.id);
    }

    /// Laid out right to left, so the first one added sits furthest right.
    fn show_input_actions(&mut self, ui: &mut egui::Ui) {
        if ui.button("Clear").clicked() {
            self.replace_input_text(String::new());
        }
        if ui.button("Open file…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .set_title("Open JSON")
                .add_filter("JSON", &["json"])
                .pick_file()
        {
            self.open_file(&path);
        }
        if ui.button("Load sample").clicked() {
            self.replace_input_text(SAMPLE_JSON.to_owned());
        }
    }

    fn show_validity_pill(&self, ui: &mut egui::Ui) {
        match &self.document {
            None => {}
            Some(Ok(_)) => {
                show_state_pill(ui, "Valid JSON", true);
            }
            Some(Err(_)) => {
                show_state_pill(ui, "Invalid JSON", false);
            }
        }
    }

    fn show_panes(&mut self, ui: &mut egui::Ui, height: f32) {
        let pane_width = ((ui.available_width() - PANE_GAP) / 2.0).floor();
        let pane_size = egui::vec2(pane_width, height);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = PANE_GAP;
            self.show_input_pane(ui, pane_size);
            self.show_output_pane(ui, pane_size);
        });
    }

    fn show_input_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let byte_count = self.input.len();
        let mut is_changed = false;
        show_panel_card(
            ui,
            "json_input_card",
            size,
            BodyPadding::EdgeToEdge,
            &mut self.input,
            |ui, _| {
                show_section_title(ui, "Input");
                if byte_count > 0 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        show_meta(ui, &format_byte_size(byte_count));
                    });
                }
            },
            |ui, input| {
                is_changed = show_json_editor(ui, "json_input", input, "Paste JSON here").changed();
            },
        );
        if is_changed {
            self.file_error = None;
            self.is_input_changed = true;
        }
    }

    fn show_output_pane(&mut self, ui: &mut egui::Ui, size: egui::Vec2) {
        let has_document = self.valid_document().is_some();
        let padding = if has_document && self.view == JsonView::Text {
            BodyPadding::EdgeToEdge
        } else {
            BodyPadding::Padded
        };
        show_panel_card(
            ui,
            "json_output_card",
            size,
            padding,
            self,
            |ui, viewer| viewer.show_output_header(ui, has_document),
            |ui, viewer| viewer.show_output_body(ui),
        );
    }

    fn show_output_header(&mut self, ui: &mut egui::Ui, has_document: bool) {
        // In a narrow window the tabs and buttons need the title's room.
        if ui.available_width() >= MIN_WIDTH_FOR_OUTPUT_TITLE {
            show_section_title(ui, "Output");
            ui.add_space(8.0);
        }
        let options = JsonView::ALL.map(|view| (view, view.label()));
        show_small_tabs(ui, &mut self.view, &options);
        if !has_document {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let copy_text = self.output.as_deref().unwrap_or_default();
            show_copy_text_button(ui, "Copy output", copy_text);
            if self.view != JsonView::Text {
                return;
            }
            let is_minified = self.output_style == OutputStyle::Minified;
            if show_small_tab(ui, "Minified", is_minified)
                .on_hover_text("Show the output on one line")
                .clicked()
            {
                self.output_style = if is_minified {
                    OutputStyle::Pretty
                } else {
                    OutputStyle::Minified
                };
                self.reformat_output();
            }
        });
    }

    fn show_output_body(&mut self, ui: &mut egui::Ui) {
        // Field borrows (not `valid_document()`) let the views take `&mut` of their own state.
        let Some(Ok(document)) = &self.document else {
            ui.weak(match self.document {
                None => "The result appears here.",
                Some(_) => "Fix the JSON on the left to see the result.",
            });
            return;
        };
        let revision = self.document_revision;
        match self.view {
            JsonView::Text => show_text_output(ui, &self.output),
            JsonView::Tree => self.tree.show(ui, document, revision),
            JsonView::Query => self.query.show(ui, document, revision, self.format_options),
            JsonView::Schema => self.schema.show(ui, document, revision),
        }
    }

    fn show_footer(&self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let shortcut = ui.ctx().format_shortcut(&FORMAT_SHORTCUT);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{shortcut} to format"))
                        .font(text_font(12.5, Weight::Regular))
                        .color(palette.text_weak),
                );
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.show_footer_facts(ui, &palette);
                });
            });
        });
    }

    fn show_footer_facts(&self, ui: &mut egui::Ui, palette: &Palette) {
        if let Some(error) = &self.file_error {
            show_status(ui, StatusTone::Error, error);
            return;
        }
        match &self.document {
            None => show_status(
                ui,
                StatusTone::Neutral,
                "Paste JSON or a raw HTTP response on the left.",
            ),
            Some(Err(error)) => show_status(ui, StatusTone::Error, &describe_error(error)),
            Some(Ok(value)) => {
                let line_count = self.input.lines().count();
                let facts = [
                    format!("{line_count} lines"),
                    format_byte_size(self.input.len()),
                    describe_shape(value),
                    describe_parse_time(self.parse_time),
                ];
                for fact in facts {
                    ui.label(
                        egui::RichText::new(fact)
                            .font(mono_font(12.5, Weight::Regular))
                            .color(palette.text_weak),
                    );
                }
            }
        }
    }
}

fn show_meta(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(mono_font(12.0, Weight::Regular))
            .color(Palette::of(ui).text_faint),
    );
}

fn show_text_output(ui: &mut egui::Ui, output: &CoreResult<String>) {
    match output {
        Ok(text) => {
            let mut read_only = text.as_str();
            show_json_editor(ui, "json_output", &mut read_only, "");
        }
        Err(error) => show_status(ui, StatusTone::Error, &error.to_string()),
    }
}

impl Tool for JsonViewer {
    fn ui(&mut self, ui: &mut egui::Ui) {
        // Taken before the editor runs, so the shortcut doesn't also type a new line.
        if ui.input_mut(|input| input.consume_shortcut(&FORMAT_SHORTCUT)) {
            self.reparse_if_changed();
            self.replace_input(OutputStyle::Pretty);
        }
        self.reparse_if_changed();
        self.show_toolbar(ui);
        ui.add_space(16.0);
        // Panes get what is left after reserving the footer, so it is never pushed off-screen.
        let body_height = (ui.available_height() - FOOTER_HEIGHT - 14.0).max(MIN_BODY_HEIGHT);
        self.show_panes(ui, body_height);
        ui.add_space(14.0);
        self.show_footer(ui);
    }
}

fn describe_shape(value: &Value) -> String {
    let stats = measure_json(value);
    format!(
        "{} objects · {} arrays · {} values · depth {}",
        stats.objects, stats.arrays, stats.scalars, stats.max_depth
    )
}

fn describe_parse_time(elapsed: Duration) -> String {
    let milliseconds = elapsed.as_millis();
    if milliseconds == 0 {
        return "Parsed in under 1 ms".to_owned();
    }
    format!("Parsed in {milliseconds} ms")
}

fn describe_error(error: &CoreError) -> String {
    match error {
        CoreError::InvalidJson { .. } => format!("Invalid JSON. {error}"),
        CoreError::InvalidInput(message) => message.clone(),
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "sizes are shown to one decimal place, far below f64 precision"
)]
fn format_byte_size(bytes: usize) -> String {
    const KIB: f64 = 1024.0;
    let size = bytes as f64;
    if size < KIB {
        return format!("{bytes} bytes");
    }
    if size < KIB * KIB {
        return format!("{:.1} KB", size / KIB);
    }
    format!("{:.1} MB", size / (KIB * KIB))
}
