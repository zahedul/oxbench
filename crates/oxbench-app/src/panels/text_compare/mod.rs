//! Text Compare: the two texts on top, their differences below, side by side or unified.

mod diff_view;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::backend::diff::{
    CompareOptions, Comparison, DEFAULT_CONTEXT_LINES, DiffStats, DisplayItem, InlineGranularity,
    UnifiedItem, arrange_unified, compare_texts, fold_unchanged, format_unified_diff,
    list_all_rows,
};
use eframe::egui;

use crate::backend::tasks::JobSlot;
use crate::components::card::card_frame;
use crate::components::chip::show_switch;
use crate::components::code_editor::{Syntax, show_numbered_editor};
use crate::components::copy_button::show_copy_text_button;
use crate::components::icon_button::show_icon_button;
use crate::components::panel_card::{BodyPadding, show_panel_card};
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::icons;
use crate::style::palette::Palette;
use diff_view::{DiffGeometry, show_side_by_side, show_unified};

const SAMPLE_ORIGINAL: &str = r#"[server]
host = "localhost"
port = 8080
workers = 4

[database]
url = "postgres://localhost/app"
pool_size = 10
timeout = 30

[logging]
level = "info"
format = "text"
"#;

const SAMPLE_CHANGED: &str = r#"[server]
host = "0.0.0.0"
port = 8080
workers = 8

[database]
url = "postgres://db.internal/app"
pool_size = 10

[logging]
level = "debug"
format = "json"
file = "/var/log/app.log"
"#;

const INPUT_HEIGHT_SHARE: f32 = 0.34;
const MIN_INPUT_HEIGHT: f32 = 110.0;
const MAX_INPUT_HEIGHT: f32 = 320.0;
const MIN_DIFF_HEIGHT: f32 = 160.0;
const SUMMARY_HEIGHT: f32 = 118.0;
const CARD_GAP: f32 = 16.0;
/// Larger inputs are compared on a background thread, since a diff of them can take seconds.
/// Smaller ones are compared at once, so their result never flickers.
const BACKGROUND_DIFF_BYTES: usize = 64 * 1024;
const DIFF_STOPPED_MESSAGE: &str = "Comparing stopped unexpectedly.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Layout {
    #[default]
    SideBySide,
    Unified,
}

impl Layout {
    const ALL: [Layout; 2] = [Layout::Unified, Layout::SideBySide];

    const fn label(self) -> &'static str {
        match self {
            Layout::SideBySide => "Side by side",
            Layout::Unified => "Inline",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    Original,
    Changed,
}

impl Pane {
    const fn title(self) -> &'static str {
        match self {
            Pane::Original => "Text A",
            Pane::Changed => "Text B",
        }
    }

    const fn id_salt(self) -> &'static str {
        match self {
            Pane::Original => "compare_original",
            Pane::Changed => "compare_changed",
        }
    }

    const fn hint(self) -> &'static str {
        match self {
            Pane::Original => "Paste the original text, or drop a file",
            Pane::Changed => "Paste the changed text, or drop a file",
        }
    }

    const fn open_label(self) -> &'static str {
        match self {
            Pane::Original => "Open a file as text A",
            Pane::Changed => "Open a file as text B",
        }
    }

    const fn default_file_name(self) -> &'static str {
        match self {
            Pane::Original => "original",
            Pane::Changed => "changed",
        }
    }
}

#[derive(Default)]
struct InputText {
    text: String,
    /// The file it was loaded from, used to name the sides of a copied patch.
    file_name: Option<String>,
}

/// The inputs a result was computed from.
#[derive(Clone, PartialEq)]
struct DiffInputs {
    original: String,
    changed: String,
    options: CompareOptions,
    should_fold_unchanged: bool,
}

/// Everything the differences pane shows, computed once per input change.
struct DiffResult {
    inputs: DiffInputs,
    comparison: Comparison,
    items: Vec<DisplayItem>,
    unified: Vec<UnifiedItem>,
    patch: String,
    geometry: DiffGeometry,
}

pub struct TextCompare {
    original: InputText,
    changed: InputText,
    options: CompareOptions,
    layout: Layout,
    should_fold_unchanged: bool,
    result: Option<DiffResult>,
    diff_job: JobSlot<DiffResult>,
    /// The inputs the background job is comparing.
    pending_inputs: Option<DiffInputs>,
    file_error: Option<String>,
    /// Where each input sat last frame, so a dropped file lands on the pane under the pointer.
    pane_rects: [Option<egui::Rect>; 2],
}

impl Default for TextCompare {
    fn default() -> Self {
        Self {
            original: InputText::default(),
            changed: InputText::default(),
            options: CompareOptions::default(),
            layout: Layout::default(),
            should_fold_unchanged: true,
            result: None,
            diff_job: JobSlot::default(),
            pending_inputs: None,
            file_error: None,
            pane_rects: [None; 2],
        }
    }
}

impl TextCompare {
    fn input(&self, pane: Pane) -> &InputText {
        match pane {
            Pane::Original => &self.original,
            Pane::Changed => &self.changed,
        }
    }

    fn input_mut(&mut self, pane: Pane) -> &mut InputText {
        match pane {
            Pane::Original => &mut self.original,
            Pane::Changed => &mut self.changed,
        }
    }

    fn holds_current_inputs(&self, inputs: &DiffInputs) -> bool {
        inputs.original == self.original.text
            && inputs.changed == self.changed.text
            && inputs.options == self.options
            && inputs.should_fold_unchanged == self.should_fold_unchanged
    }

    fn refresh_result(&mut self, ctx: &egui::Context) {
        self.take_finished_diff();
        let is_result_fresh = self
            .result
            .as_ref()
            .is_some_and(|result| self.holds_current_inputs(&result.inputs));
        let is_diff_pending = self
            .pending_inputs
            .as_ref()
            .is_some_and(|inputs| self.holds_current_inputs(inputs));
        if is_result_fresh || is_diff_pending {
            return;
        }
        let inputs = DiffInputs {
            original: self.original.text.clone(),
            changed: self.changed.text.clone(),
            options: self.options,
            should_fold_unchanged: self.should_fold_unchanged,
        };
        let patch_names = self.patch_names();
        if inputs.original.len() + inputs.changed.len() < BACKGROUND_DIFF_BYTES {
            self.diff_job = JobSlot::Idle;
            self.pending_inputs = None;
            self.result = Some(compute_result(inputs, &patch_names));
            return;
        }
        self.pending_inputs = Some(inputs.clone());
        self.diff_job
            .start(ctx, move || compute_result(inputs, &patch_names));
    }

    fn take_finished_diff(&mut self) {
        self.diff_job.poll();
        if !matches!(self.diff_job, JobSlot::Finished(_)) {
            return;
        }
        if let JobSlot::Finished(result) = std::mem::take(&mut self.diff_job) {
            self.result = Some(result);
            self.pending_inputs = None;
        }
    }

    fn patch_names(&self) -> [String; 2] {
        [Pane::Original, Pane::Changed].map(|pane| {
            self.input(pane)
                .file_name
                .clone()
                .unwrap_or_else(|| pane.default_file_name().to_owned())
        })
    }

    fn load_file(&mut self, pane: Pane, path: &Path) {
        let file_name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.file_error = Some(format!("Couldn't open {file_name}: {error}."));
                return;
            }
        };
        let Ok(text) = String::from_utf8(bytes) else {
            self.file_error = Some(format!(
                "{file_name} isn't UTF-8 text, so it can't be compared."
            ));
            return;
        };
        self.file_error = None;
        *self.input_mut(pane) = InputText {
            text,
            file_name: Some(file_name),
        };
    }

    fn take_dropped_files(&mut self, ctx: &egui::Context) {
        let (paths, pointer): (Vec<PathBuf>, _) = ctx.input(|input| {
            let paths = input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .collect();
            (paths, input.pointer.latest_pos())
        });
        match paths.as_slice() {
            [] => {}
            [path] => self.load_file(self.choose_drop_target(pointer), path),
            [original, changed, ..] => {
                self.load_file(Pane::Original, original);
                self.load_file(Pane::Changed, changed);
            }
        }
    }

    /// The pane under the pointer; otherwise the first empty one.
    fn choose_drop_target(&self, pointer: Option<egui::Pos2>) -> Pane {
        let [original_rect, changed_rect] = self.pane_rects;
        let is_over = |rect: Option<egui::Rect>| {
            pointer.is_some_and(|pos| rect.is_some_and(|rect| rect.contains(pos)))
        };
        if is_over(changed_rect) {
            return Pane::Changed;
        }
        if is_over(original_rect) {
            return Pane::Original;
        }
        if !self.original.text.is_empty() && self.changed.text.is_empty() {
            return Pane::Changed;
        }
        Pane::Original
    }

    fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        let changed_lines = self.changed_line_count();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let options = Layout::ALL.map(|layout| (layout, layout.label()));
            show_view_tabs(ui, &mut self.layout, &options);
            show_switch(ui, &mut self.options.should_ignore_case, "Ignore case");
            show_switch(
                ui,
                &mut self.options.should_ignore_whitespace,
                "Ignore whitespace",
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if let Some(count) = changed_lines {
                    let text = match count {
                        1 => "1 changed line".to_owned(),
                        count => format!("{count} changed lines"),
                    };
                    let tone = if count == 0 {
                        PillTone::Success
                    } else {
                        PillTone::Accent
                    };
                    show_tone_pill(ui, &text, tone);
                    ui.add_space(4.0);
                }
                self.show_actions(ui);
            });
        });
        ui.add_space(16.0);
    }

    /// Laid out right to left, so the first one added sits furthest right.
    fn show_actions(&mut self, ui: &mut egui::Ui) {
        if ui.button("Clear").clicked() {
            self.original = InputText::default();
            self.changed = InputText::default();
            self.file_error = None;
        }
        if ui
            .button("Swap")
            .on_hover_text("Swap the two texts")
            .clicked()
        {
            std::mem::swap(&mut self.original, &mut self.changed);
        }
        if ui.button("Load sample").clicked() {
            self.original = sample_input(SAMPLE_ORIGINAL);
            self.changed = sample_input(SAMPLE_CHANGED);
            self.file_error = None;
        }
    }

    /// Lines that differ, once there is something to compare.
    fn changed_line_count(&self) -> Option<usize> {
        let has_input = !self.original.text.is_empty() || !self.changed.text.is_empty();
        let stats = self.result.as_ref()?.comparison.stats;
        has_input.then_some(stats.added + stats.removed + stats.changed)
    }

    fn show_inputs(&mut self, ui: &mut egui::Ui, height: f32) {
        let pane_width = ((ui.available_width() - CARD_GAP) / 2.0).floor();
        let size = egui::vec2(pane_width, height);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            self.pane_rects[0] = Some(self.show_input(ui, Pane::Original, size));
            self.pane_rects[1] = Some(self.show_input(ui, Pane::Changed, size));
        });
        ui.add_space(CARD_GAP);
    }

    fn show_input(&mut self, ui: &mut egui::Ui, pane: Pane, size: egui::Vec2) -> egui::Rect {
        let palette = Palette::of(ui);
        let mut is_open_clicked = false;
        let file_name = self.input(pane).file_name.clone();
        let mut rect = egui::Rect::NOTHING;
        show_panel_card(
            ui,
            pane.id_salt(),
            size,
            BodyPadding::EdgeToEdge,
            self.input_mut(pane),
            |ui, _| {
                show_section_title(ui, pane.title());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    is_open_clicked =
                        show_icon_button(ui, icons::FOLDER_OPEN, pane.open_label()).clicked();
                    if let Some(name) = &file_name {
                        ui.label(
                            egui::RichText::new(name)
                                .size(12.0)
                                .color(palette.text_weak),
                        );
                    }
                });
            },
            |ui, input| {
                rect = ui.max_rect();
                show_numbered_editor(
                    ui,
                    pane.id_salt(),
                    &mut input.text,
                    pane.hint(),
                    Syntax::Plain,
                );
            },
        );
        if is_open_clicked
            && let Some(path) = rfd::FileDialog::new()
                .set_title(pane.open_label())
                .pick_file()
        {
            self.load_file(pane, &path);
        }
        rect
    }

    fn show_differences(&mut self, ui: &mut egui::Ui, height: f32) {
        let size = egui::vec2(ui.available_width(), height);
        let has_diff = self.result.is_some() && self.has_input();
        let padding = if has_diff {
            BodyPadding::EdgeToEdge
        } else {
            BodyPadding::Padded
        };
        show_panel_card(
            ui,
            "compare_differences",
            size,
            padding,
            self,
            |ui, compare| compare.show_differences_header(ui),
            |ui, compare| compare.show_differences_body(ui),
        );
    }

    fn has_input(&self) -> bool {
        !self.original.text.is_empty() || !self.changed.text.is_empty()
    }

    fn show_differences_header(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.x = 16.0;
        show_section_title(ui, "Differences");
        show_switch(ui, &mut self.should_fold_unchanged, "Only changed lines");
        let label = ui.label(egui::RichText::new("Highlight").color(Palette::of(ui).text_weak));
        let combo = egui::ComboBox::from_id_salt("compare_granularity")
            .selected_text(self.options.inline_granularity.label())
            .show_ui(ui, |ui| {
                for granularity in InlineGranularity::ALL {
                    ui.selectable_value(
                        &mut self.options.inline_granularity,
                        granularity,
                        granularity.label(),
                    );
                }
            });
        // Names the dropdown for screen readers, since its visible label sits beside it.
        let _ = combo.response.labelled_by(label.id);
        let is_comparing = self.diff_job.is_running();
        let has_input = self.has_input();
        let Some(result) = &self.result else {
            return;
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !has_input {
                return;
            }
            show_copy_text_button(ui, "Copy patch", &result.patch)
                .on_hover_text("Copy the differences as a unified diff");
            if is_comparing {
                ui.spinner().on_hover_text("Comparing the latest edits…");
            }
        });
    }

    fn show_differences_body(&mut self, ui: &mut egui::Ui) {
        let has_diff_stopped = matches!(self.diff_job, JobSlot::Lost);
        let has_input = self.has_input();
        let Some(result) = &self.result else {
            if self.diff_job.is_running() {
                show_comparing(ui);
            }
            if has_diff_stopped {
                show_status(ui, StatusTone::Error, DIFF_STOPPED_MESSAGE);
            }
            return;
        };
        let stats = result.comparison.stats;
        let mut notices = Vec::new();
        if let Some(error) = &self.file_error {
            notices.push((StatusTone::Error, error.clone()));
        }
        if has_diff_stopped {
            notices.push((StatusTone::Error, DIFF_STOPPED_MESSAGE.to_owned()));
        }
        if has_input && !stats.has_differences() {
            notices.push((StatusTone::Success, describe_no_differences(self.options)));
        }
        if !notices.is_empty() || !has_input {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    for (tone, text) in &notices {
                        show_status(ui, *tone, text);
                    }
                    if !has_input {
                        ui.weak("Paste or open two texts to see what changed.");
                    }
                });
        }
        if !has_input || (!stats.has_differences() && self.should_fold_unchanged) {
            return;
        }
        let was_fold_clicked = match self.layout {
            Layout::SideBySide => {
                show_side_by_side(ui, &result.comparison.rows, &result.items, result.geometry)
            }
            Layout::Unified => show_unified(
                ui,
                &result.comparison.rows,
                &result.unified,
                result.geometry,
            ),
        };
        if was_fold_clicked {
            self.should_fold_unchanged = false;
        }
    }

    fn show_summary_card(&self, ui: &mut egui::Ui) {
        let Some(result) = &self.result else {
            return;
        };
        if !self.has_input() {
            return;
        }
        let stats = result.comparison.stats;
        let palette = Palette::of(ui);
        ui.add_space(CARD_GAP);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, "Summary");
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                show_summary(ui, stats);
            });
        });
    }
}

impl Tool for TextCompare {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.take_dropped_files(ui.ctx());
        self.show_toolbar(ui);
        self.refresh_result(ui.ctx());
        let summary_height = if self.changed_line_count().is_some() {
            SUMMARY_HEIGHT + CARD_GAP
        } else {
            0.0
        };
        let available = ui.available_height() - summary_height;
        let input_height =
            (available * INPUT_HEIGHT_SHARE).clamp(MIN_INPUT_HEIGHT, MAX_INPUT_HEIGHT);
        self.show_inputs(ui, input_height);
        let diff_height = (available - input_height - CARD_GAP).max(MIN_DIFF_HEIGHT);
        self.show_differences(ui, diff_height);
        self.show_summary_card(ui);
    }
}

fn sample_input(text: &str) -> InputText {
    InputText {
        text: text.to_owned(),
        file_name: None,
    }
}

fn compute_result(inputs: DiffInputs, patch_names: &[String; 2]) -> DiffResult {
    let comparison = compare_texts(&inputs.original, &inputs.changed, inputs.options);
    let rows = &comparison.rows;
    let items = if inputs.should_fold_unchanged {
        fold_unchanged(rows, DEFAULT_CONTEXT_LINES)
    } else {
        list_all_rows(rows)
    };
    let unified = arrange_unified(rows, &items);
    let [left_name, right_name] = patch_names;
    let patch = format_unified_diff(rows, left_name, right_name, DEFAULT_CONTEXT_LINES);
    let geometry = DiffGeometry::measure(rows);
    DiffResult {
        inputs,
        comparison,
        items,
        unified,
        patch,
        geometry,
    }
}

fn show_comparing(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.weak("Comparing…");
    });
}

fn show_summary(ui: &mut egui::Ui, stats: DiffStats) {
    let palette = Palette::of(ui);
    let counts = [
        (stats.removed, "removed", PillTone::Error),
        (stats.added, "added", PillTone::Success),
        (stats.changed, "changed", PillTone::Warning),
    ];
    for (count, word, tone) in counts {
        let tone = if count == 0 { PillTone::Neutral } else { tone };
        show_tone_pill(ui, &format!("{count} {word}"), tone);
    }
    let differing = stats.added + stats.removed + stats.changed;
    let total = differing + stats.unchanged;
    ui.label(
        egui::RichText::new(format!(
            "{differing} of {total} lines differ · compared on this device"
        ))
        .size(12.5)
        .color(palette.text_weak),
    );
}

fn describe_no_differences(options: CompareOptions) -> String {
    let ignored = match (options.should_ignore_case, options.should_ignore_whitespace) {
        (false, false) => return "The texts are identical.".to_owned(),
        (true, false) => "case",
        (false, true) => "whitespace",
        (true, true) => "case and whitespace",
    };
    format!("No differences, ignoring {ignored}.")
}
