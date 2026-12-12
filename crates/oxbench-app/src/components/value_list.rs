use eframe::egui;

use crate::components::copy_button::show_copy_text_button;
use crate::style::fonts::{Weight, mono_family};
use crate::style::palette::Palette;

const MIN_LABEL_WIDTH: f32 = 90.0;
const MAX_LABEL_WIDTH: f32 = 170.0;
const LABEL_GAP: f32 = 14.0;
/// Room left for the "Copy" button, so a value knows how wide it may grow.
const COPY_BUTTON_WIDTH: f32 = 64.0;
const COPY_BUTTON_HEIGHT: f32 = 28.0;
const MIN_VALUE_WIDTH: f32 = 80.0;
const ROW_PADDING_Y: f32 = 8.0;

/// One labelled result, such as "UTC" and its date.
pub struct ValueRow {
    pub label: String,
    pub value: String,
    /// What the copy button copies; the value unless set with `copying`.
    pub copy_text: String,
    pub has_copy_button: bool,
}

impl ValueRow {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        let value = value.into();
        Self {
            label: label.into(),
            copy_text: value.clone(),
            value,
            has_copy_button: true,
        }
    }

    /// Copies `text` instead of the shown value, such as a raw timestamp shown with its date.
    pub fn copying(mut self, text: &str) -> Self {
        text.clone_into(&mut self.copy_text);
        self
    }

    /// For values nobody pastes anywhere, such as counts.
    pub fn without_copy(mut self) -> Self {
        self.has_copy_button = false;
        self
    }
}

/// Label, selectable monospace value and a copy button per row, with a line between rows.
/// Labels share one column width; long values wrap within the space left beside them.
pub fn show_value_list(ui: &mut egui::Ui, rows: &[ValueRow]) {
    let palette = Palette::of(ui);
    let label_width = measure_label_column(ui, rows);
    let row_height = COPY_BUTTON_HEIGHT;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for row in rows {
            paint_divider(ui, &palette);
            ui.add_space(ROW_PADDING_Y);
            // Top-aligned with equal minimum heights, so a label stays level with the first
            // line of a value that wraps.
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(label_width, row_height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_width);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&row.label)
                                    .size(12.5)
                                    .color(palette.text_weak),
                            )
                            .truncate(),
                        );
                    },
                );
                let value_width =
                    (ui.available_width() - COPY_BUTTON_WIDTH - ui.spacing().item_spacing.x)
                        .max(MIN_VALUE_WIDTH);
                ui.allocate_ui_with_layout(
                    egui::vec2(value_width, row_height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_size(egui::vec2(value_width, row_height));
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&row.value)
                                    .family(mono_family(Weight::Medium))
                                    .size(13.0)
                                    .color(palette.text),
                            )
                            .wrap(),
                        );
                    },
                );
                if row.has_copy_button {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        show_copy_text_button(ui, &format!("Copy {}", row.label), &row.copy_text);
                    });
                }
            });
            ui.add_space(ROW_PADDING_Y);
        }
    });
}

fn paint_divider(ui: &mut egui::Ui, palette: &Palette) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, palette.divider),
    );
}

fn measure_label_column(ui: &egui::Ui, rows: &[ValueRow]) -> f32 {
    let font = egui::FontId::proportional(12.5);
    let widest = rows
        .iter()
        .map(|row| {
            ui.painter()
                .layout_no_wrap(row.label.clone(), font.clone(), egui::Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    (widest + LABEL_GAP).clamp(MIN_LABEL_WIDTH, MAX_LABEL_WIDTH)
}
