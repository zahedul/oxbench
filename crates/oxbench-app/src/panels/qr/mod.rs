//! QR Generator: text or a Wi-Fi network, previewed live and exported as PNG or SVG.

mod preview;

#[cfg(test)]
mod tests;

use crate::backend::CoreResult;
use crate::backend::qr::{
    DEFAULT_QUIET_ZONE, ErrorCorrection, QrMatrix, QrStyle, Rgb, WifiNetwork, WifiSecurity,
    build_wifi_payload, encode_qr, render_png, render_svg,
};
use eframe::egui::{self, Color32};

use crate::backend::cached::Cached;
use crate::backend::save_file::{Readers, SaveOutcome, save_with_dialog};
use crate::components::card::card_frame;
use crate::components::copy_button::show_copy_button;
use crate::components::form::{
    show_checkbox_row, show_choice_row, show_custom_row, show_form, show_row_label,
};
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::section_title::show_section_title;
use crate::components::slider::show_labelled_slider;
use crate::components::status::{StatusTone, show_status};
use crate::components::view_tabs::show_small_tabs;
use crate::panels::tool::Tool;
use crate::style::palette::Palette;
use preview::{show_preview, to_color_image};

const MAX_QUIET_ZONE: usize = 10;
const EXPORT_SIZES: [usize; 5] = [128, 256, 512, 1024, 2048];
const DEFAULT_EXPORT_SIZE: usize = 512;
const CARD_GAP: f32 = 16.0;
const PREVIEW_SIDE: f32 = 280.0;
const SWATCH_SIZE: f32 = 36.0;
const CODE_COLORS: [(Color32, &str); 4] = [
    (Color32::BLACK, "Black"),
    (Color32::from_rgb(0x1F, 0x5C, 0x4A), "Green"),
    (Color32::from_rgb(0xB0, 0x4A, 0x2A), "Rust"),
    (Color32::from_rgb(0x1D, 0x4E, 0xD8), "Blue"),
];
/// Below this contrast ratio many phone cameras struggle to read a code.
const MIN_CONTRAST_RATIO: f32 = 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ContentKind {
    #[default]
    Text,
    Wifi,
}

pub struct QrGenerator {
    content_kind: ContentKind,
    text: String,
    wifi: WifiNetwork,
    is_password_revealed: bool,
    correction: ErrorCorrection,
    quiet_zone: usize,
    dark: Color32,
    light: Color32,
    export_size: usize,
    matrix: Option<Cached<(String, ErrorCorrection), CoreResult<QrMatrix>>>,
    save_outcome: Option<SaveOutcome>,
}

impl Default for QrGenerator {
    fn default() -> Self {
        Self {
            content_kind: ContentKind::default(),
            text: String::new(),
            wifi: WifiNetwork::default(),
            is_password_revealed: false,
            correction: ErrorCorrection::default(),
            quiet_zone: DEFAULT_QUIET_ZONE,
            dark: Color32::BLACK,
            light: Color32::WHITE,
            export_size: DEFAULT_EXPORT_SIZE,
            matrix: None,
            save_outcome: None,
        }
    }
}

impl QrGenerator {
    /// What the code encodes; empty when there is nothing to show yet.
    fn payload(&self) -> String {
        match self.content_kind {
            ContentKind::Text => self.text.clone(),
            ContentKind::Wifi if self.wifi.ssid.is_empty() => String::new(),
            ContentKind::Wifi => build_wifi_payload(&self.wifi),
        }
    }

    fn style(&self) -> QrStyle {
        QrStyle {
            quiet_zone: self.quiet_zone,
            dark: to_rgb(self.dark),
            light: to_rgb(self.light),
        }
    }

    fn refresh_matrix(&mut self) {
        let key = (self.payload(), self.correction);
        Cached::refresh(&mut self.matrix, key, |(payload, correction)| {
            encode_qr(payload, *correction)
        });
    }

    fn show_content_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal(|ui| {
                show_section_title(ui, "Content");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let kinds = [
                        (ContentKind::Wifi, "Wi-Fi"),
                        (ContentKind::Text, "Text or link"),
                    ];
                    show_small_tabs(ui, &mut self.content_kind, &kinds);
                });
            });
            match self.content_kind {
                ContentKind::Text => {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.text)
                            .id_salt("qr_text")
                            .code_editor()
                            .hint_text("https://example.com")
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                }
                ContentKind::Wifi => self.show_wifi_form(ui),
            }
            let bytes = self.payload().len();
            if bytes > 0 {
                ui.label(
                    egui::RichText::new(format!("{bytes} bytes to encode."))
                        .size(12.0)
                        .color(palette.text_faint),
                );
            }
            ui.add_space(6.0);
            self.show_size_and_correction(ui);
            ui.add_space(6.0);
            self.show_colours(ui);
            ui.add_space(6.0);
            let margin = format!("{} modules", self.quiet_zone);
            show_labelled_slider(
                ui,
                "Margin",
                &mut self.quiet_zone,
                0..=MAX_QUIET_ZONE,
                &margin,
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Higher error correction survives smudges and logos, but makes a denser code.",
                )
                .size(12.0)
                .color(palette.text_faint),
            );
            if contrast_ratio(self.dark, self.light) < MIN_CONTRAST_RATIO {
                show_status(
                    ui,
                    StatusTone::Warning,
                    "Low contrast: scanners need a dark code on a light background.",
                );
            }
        });
    }

    fn show_size_and_correction(&mut self, ui: &mut egui::Ui) {
        ui.columns(2, |columns| {
            let label = show_row_label(&mut columns[0], "Size");
            let size_combo = egui::ComboBox::from_id_salt("qr_size")
                .width(columns[0].available_width())
                .selected_text(describe_size(self.export_size))
                .show_ui(&mut columns[0], |ui| {
                    for size in EXPORT_SIZES {
                        ui.selectable_value(&mut self.export_size, size, describe_size(size));
                    }
                });
            let _ = size_combo.response.labelled_by(label.id);
            let label = show_row_label(&mut columns[1], "Error correction");
            let correction_combo = egui::ComboBox::from_id_salt("qr_correction")
                .width(columns[1].available_width())
                .selected_text(self.correction.label())
                .show_ui(&mut columns[1], |ui| {
                    for level in ErrorCorrection::ALL {
                        ui.selectable_value(&mut self.correction, level, level.label());
                    }
                });
            let _ = correction_combo.response.labelled_by(label.id);
        });
    }

    fn show_colours(&mut self, ui: &mut egui::Ui) {
        show_row_label(ui, "Colors");
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (color, name) in CODE_COLORS {
                if show_swatch(ui, color, name, self.dark == color).clicked() {
                    self.dark = color;
                }
            }
            ui.add_space(4.0);
            ui.color_edit_button_srgba(&mut self.dark)
                .on_hover_text("Any code colour");
            ui.label(egui::RichText::new("Custom").color(Palette::of(ui).text_weak));
            ui.add_space(12.0);
            ui.color_edit_button_srgba(&mut self.light);
            ui.label(egui::RichText::new("Background").color(Palette::of(ui).text_weak));
        });
    }

    fn show_wifi_form(&mut self, ui: &mut egui::Ui) {
        show_form(ui, "qr_wifi", |ui| {
            show_custom_row(ui, "Network", |ui, label_id| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.wifi.ssid)
                        .align(egui::Align2::LEFT_CENTER)
                        .id_salt("qr_wifi_ssid")
                        .hint_text("Network name (SSID)")
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label_id);
            });
            let securities = WifiSecurity::ALL.map(|security| (security, security.label()));
            show_choice_row(ui, "Security", &mut self.wifi.security, &securities);
            if self.wifi.security != WifiSecurity::Open {
                show_custom_row(ui, "Password", |ui, label_id| {
                    show_secret_field(
                        ui,
                        "qr_wifi_password",
                        &mut self.wifi.password,
                        "Network password",
                        &mut self.is_password_revealed,
                    )
                    .labelled_by(label_id);
                });
            }
            show_checkbox_row(
                ui,
                "Visibility",
                &mut [(&mut self.wifi.is_hidden, "Hidden network")],
            );
        });
    }

    fn show_preview_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let style = self.style();
        let export_size = self.export_size;
        let content_kind = self.content_kind;
        let correction = self.correction;
        let Some(cached) = &self.matrix else {
            return;
        };
        let mut outcome = None;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "Preview");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{} px", describe_size(export_size)))
                            .size(12.0)
                            .color(palette.text_weak),
                    );
                });
            });
            ui.add_space(10.0);
            let matrix = match &cached.value {
                Ok(matrix) => matrix,
                Err(_) if cached.key.0.is_empty() => {
                    ui.weak(match content_kind {
                        ContentKind::Text => "Type text or a link to make a QR code.",
                        ContentKind::Wifi => "Enter the network name to make a join code.",
                    });
                    return;
                }
                Err(error) => {
                    show_status(ui, StatusTone::Error, &error.to_string());
                    return;
                }
            };
            ui.vertical_centered(|ui| {
                ui.scope(|ui| {
                    ui.set_max_width(PREVIEW_SIDE);
                    show_preview(ui, matrix, style);
                });
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Version {} · {} × {} modules · {} error correction",
                        matrix.version,
                        matrix.width,
                        matrix.width,
                        correction.label()
                    ))
                    .size(12.0)
                    .color(palette.text_weak),
                );
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    outcome = show_export_buttons(ui, matrix, style, export_size);
                });
            });
        });
        if outcome.is_some() {
            self.save_outcome = outcome;
        }
        if let Some(outcome) = &self.save_outcome {
            let tone = match outcome {
                SaveOutcome::Saved { .. } => StatusTone::Success,
                SaveOutcome::Failed { .. } => StatusTone::Error,
            };
            ui.add_space(8.0);
            show_status(ui, tone, &outcome.describe());
        }
    }
}

impl Tool for QrGenerator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.refresh_matrix();
        egui::ScrollArea::vertical()
            .id_salt("qr_page")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                ui.columns(2, |columns| {
                    self.show_content_card(&mut columns[0]);
                    self.show_preview_card(&mut columns[1]);
                });
            });
    }
}

/// Download PNG, Download SVG, Copy (the image) and Copy SVG. Returns what a save did;
/// `None` if nothing was saved.
fn show_export_buttons(
    ui: &mut egui::Ui,
    matrix: &QrMatrix,
    style: QrStyle,
    export_size: usize,
) -> Option<SaveOutcome> {
    let svg = render_svg(matrix, style, pixel_size(export_size));
    ui.spacing_mut().item_spacing.x = 8.0;
    let mut outcome = None;
    let download_png = primary_button(ui, "Download PNG");
    if ui
        .add(download_png)
        .on_hover_text(format!("{export_size} × {export_size} pixels"))
        .clicked()
    {
        outcome = save_png(matrix, style, export_size);
    }
    if ui.button("Download SVG").clicked() {
        outcome = save_with_dialog(
            "Save QR code",
            "qr-code.svg",
            Some(("SVG image", &["svg"])),
            svg.as_bytes(),
            Readers::Anyone,
        );
    }
    if ui.button("Copy").on_hover_text("Copy the image").clicked() {
        ui.ctx()
            .copy_image(to_color_image(matrix, style, export_size));
    }
    show_copy_button(ui, "Copy SVG", &svg).on_hover_text("Copy the SVG markup");
    outcome
}

/// `None` when the save dialog was cancelled.
fn save_png(matrix: &QrMatrix, style: QrStyle, export_size: usize) -> Option<SaveOutcome> {
    let bytes = match render_png(matrix, style, pixel_size(export_size)) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Some(SaveOutcome::Failed {
                message: error.to_string(),
            });
        }
    };
    save_with_dialog(
        "Save QR code",
        "qr-code.png",
        Some(("PNG image", &["png"])),
        &bytes,
        Readers::Anyone,
    )
}

fn describe_size(size: usize) -> String {
    format!("{size} × {size}")
}

/// A rounded colour square that picks a preset, ringed when chosen.
fn show_swatch(ui: &mut egui::Ui, color: Color32, name: &str, is_selected: bool) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(SWATCH_SIZE, SWATCH_SIZE), egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, name));
    let painter = ui.painter();
    painter.rect_filled(rect.shrink(3.0), 7, color);
    if is_selected {
        painter.rect_stroke(
            rect,
            9,
            egui::Stroke::new(2.0, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(name)
}

fn pixel_size(export_size: usize) -> u32 {
    u32::try_from(export_size).unwrap_or(u32::MAX)
}

fn to_rgb(color: Color32) -> Rgb {
    [color.r(), color.g(), color.b()]
}

/// The WCAG contrast ratio, from 1 (none) to 21 (black on white).
fn contrast_ratio(first: Color32, second: Color32) -> f32 {
    let (first, second) = (relative_luminance(first), relative_luminance(second));
    let (lighter, darker) = if first > second {
        (first, second)
    } else {
        (second, first)
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn relative_luminance(color: Color32) -> f32 {
    let linear = |channel: u8| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.039_28 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
}
