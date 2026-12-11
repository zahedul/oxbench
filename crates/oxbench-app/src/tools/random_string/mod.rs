//! Random String: Nano IDs, custom alphabets, and random bytes as hex or Base64.

#[cfg(test)]
mod tests;

use eframe::egui;
use oxbench_core::CoreResult;
use oxbench_core::random_string::{
    MAX_COUNT, MAX_LENGTH, RandomFormat, RandomSpec, entropy_bits, generate_random_strings,
    resolve_alphabet,
};

use crate::cached::Cached;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;
use crate::tool::Tool;
use crate::widgets::card::card_frame;
use crate::widgets::chip::{show_chip, show_switch};
use crate::widgets::copy_button::{show_copy_button, show_copy_text_button};
use crate::widgets::form::show_row_label;
use crate::widgets::icon_button::primary_button;
use crate::widgets::pill::{PillTone, show_tone_pill};
use crate::widgets::section_title::show_section_title;
use crate::widgets::status::{StatusTone, show_status};

const MIN_BODY_HEIGHT: f32 = 160.0;
const DEFAULT_COUNT: usize = 5;
const CARD_GAP: f32 = 16.0;
const OPTIONS_SHARE: f32 = 0.42;
const MIN_OPTIONS_WIDTH: f32 = 300.0;
const FIELD_HEIGHT: f32 = 40.0;
const GENERATE_HEIGHT: f32 = 40.0;
const ROW_HEIGHT: f32 = 52.0;
/// The card's title, Copy all button and note, so the rows can fill the rest.
const LIST_CHROME_HEIGHT: f32 = 150.0;
const MIN_LIST_HEIGHT: f32 = 160.0;

#[derive(Clone, PartialEq)]
struct GenerateKey {
    format: RandomFormat,
    length: usize,
    count: usize,
    custom_alphabet: String,
    is_excluding_look_alikes: bool,
}

impl GenerateKey {
    fn spec(&self) -> RandomSpec<'_> {
        RandomSpec {
            format: self.format,
            length: self.length,
            custom_alphabet: &self.custom_alphabet,
            is_excluding_look_alikes: self.is_excluding_look_alikes,
        }
    }
}

pub struct RandomStringGenerator {
    format: RandomFormat,
    length: usize,
    count: usize,
    custom_alphabet: String,
    is_excluding_look_alikes: bool,
    generated: Option<Cached<GenerateKey, CoreResult<Vec<String>>>>,
}

impl Default for RandomStringGenerator {
    fn default() -> Self {
        let format = RandomFormat::default();
        Self {
            format,
            length: format.default_length(),
            count: DEFAULT_COUNT,
            custom_alphabet: "abcdef0123456789".to_owned(),
            is_excluding_look_alikes: false,
            generated: None,
        }
    }
}

impl RandomStringGenerator {
    fn current_key(&self) -> GenerateKey {
        GenerateKey {
            format: self.format,
            length: self.length,
            count: self.count,
            custom_alphabet: self.custom_alphabet.clone(),
            is_excluding_look_alikes: self.is_excluding_look_alikes,
        }
    }

    fn refresh_generated(&mut self) {
        let key = self.current_key();
        Cached::refresh(&mut self.generated, key, |key| {
            generate_random_strings(&key.spec(), key.count, &mut rand::rng())
        });
    }

    fn generated_text(&self) -> String {
        match self.generated.as_ref().map(|cached| &cached.value) {
            Some(Ok(strings)) => strings.join("\n"),
            _ => String::new(),
        }
    }

    fn show_options_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Options");
            ui.add_space(2.0);
            self.show_format_chips(ui);
            ui.add_space(4.0);
            let length_label = if self.format.is_byte_based() {
                "Bytes"
            } else {
                "Characters"
            };
            show_number_field(ui, length_label, &mut self.length, MAX_LENGTH);
            if !self.format.is_byte_based() {
                self.show_alphabet(ui);
                show_switch(
                    ui,
                    &mut self.is_excluding_look_alikes,
                    "Leave out 0 O o 1 l I",
                );
            }
            show_number_field(ui, "Count", &mut self.count, MAX_COUNT);
            ui.add_space(6.0);
            let generate = primary_button(ui, "Generate");
            if ui
                .add_sized([ui.available_width(), GENERATE_HEIGHT], generate)
                .on_hover_text("Make new strings with these options")
                .clicked()
            {
                self.generated = None;
                self.refresh_generated();
            }
        });
    }

    fn show_format_chips(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for format in RandomFormat::ALL {
                if show_chip(ui, short_label(format), self.format == format).clicked()
                    && self.format != format
                {
                    self.format = format;
                    self.length = format.default_length();
                }
            }
        });
    }

    /// The custom alphabet to edit, or the preset one to read.
    fn show_alphabet(&mut self, ui: &mut egui::Ui) {
        let label = show_row_label(ui, "Alphabet");
        if self.format == RandomFormat::Custom {
            let _ = ui
                .add(
                    egui::TextEdit::singleline(&mut self.custom_alphabet)
                        .id_salt("random_alphabet")
                        .font(egui::TextStyle::Monospace)
                        .hint_text("Characters to pick from")
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            return;
        }
        let key = self.current_key();
        let alphabet: String = resolve_alphabet(&key.spec()).map_or_else(
            |_| String::new(),
            |characters| characters.into_iter().collect(),
        );
        let mut read_only = alphabet.as_str();
        let _ = ui
            .add(
                egui::TextEdit::singleline(&mut read_only)
                    .id_salt("random_preset_alphabet")
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label.id);
    }

    fn show_generated_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let bits = entropy_bits(&self.current_key().spec()).ok();
        let max_list_height = (ui.available_height() - LIST_CHROME_HEIGHT).max(MIN_LIST_HEIGHT);
        let text = self.generated_text();
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "Generated");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(bits) = bits {
                        show_tone_pill(ui, &format!("≈ {bits:.0} bits each"), PillTone::Success);
                    }
                });
            });
            ui.add_space(8.0);
            match self.generated.as_ref().map(|cached| &cached.value) {
                Some(Ok(strings)) => {
                    ui.scope(|ui| show_string_rows(ui, strings, max_list_height));
                }
                Some(Err(error)) => show_status(ui, StatusTone::Error, &error.to_string()),
                None => {}
            }
            ui.add_space(10.0);
            show_copy_button(ui, "Copy all", &text);
            if let Some(bits) = bits {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(describe_entropy(bits))
                        .size(12.0)
                        .color(palette.text_faint),
                );
            }
        });
    }
}

impl Tool for RandomStringGenerator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.refresh_generated();
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let options_width =
            ((ui.available_width() - CARD_GAP) * OPTIONS_SHARE).max(MIN_OPTIONS_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(options_width, height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("random_options")
                    .show(ui, |ui| {
                        ui.vertical(|ui| self.show_options_card(ui));
                    });
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                ui.vertical(|ui| self.show_generated_card(ui));
            });
        });
    }
}

/// One row per string with its own Copy button; only the rows in view are laid out.
fn show_string_rows(ui: &mut egui::Ui, strings: &[String], max_height: f32) {
    let palette = Palette::of(ui);
    // `show_rows` adds this spacing to every row's height, and the rows sit flush.
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .id_salt("random_rows")
        .max_height(max_height)
        .auto_shrink([false, true])
        .show_rows(ui, ROW_HEIGHT, strings.len(), |ui, range| {
            for (index, value) in strings
                .iter()
                .enumerate()
                .skip(range.start)
                .take(range.len())
            {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_HEIGHT),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    egui::Stroke::new(1.0, palette.divider),
                );
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("random_row", index))
                        .max_rect(rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                show_copy_text_button(&mut row, &format!("Copy string {}", index + 1), value);
                row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(value)
                                .font(mono_font(15.0, Weight::Medium))
                                .color(palette.text),
                        )
                        .truncate(),
                    );
                });
            }
        });
}

/// A labelled number field as wide as the card.
fn show_number_field(ui: &mut egui::Ui, label: &str, value: &mut usize, max: usize) {
    let label = show_row_label(ui, label);
    let _ = ui
        .add_sized(
            [ui.available_width(), FIELD_HEIGHT],
            egui::DragValue::new(value).range(1..=max),
        )
        .labelled_by(label.id);
}

const fn short_label(format: RandomFormat) -> &'static str {
    match format {
        RandomFormat::NanoId => "Nano ID",
        RandomFormat::Alphanumeric => "A–z 0–9",
        RandomFormat::Numeric => "0–9",
        RandomFormat::Custom => "Custom",
        RandomFormat::Hex => "Hex",
        RandomFormat::Base64Url => "Base64URL",
        RandomFormat::Base64 => "Base64",
    }
}

fn describe_entropy(bits: f64) -> String {
    // 120 bits puts guessing out of reach; UUID v4 has 122 and Nano ID 126.
    let verdict = if bits >= 120.0 {
        "enough for secrets and API keys"
    } else if bits >= 64.0 {
        "fine for IDs; use 120 or more for secrets"
    } else {
        "guessable; use for codes that expire quickly"
    };
    format!("About {bits:.0} bits of randomness each: {verdict}.")
}
