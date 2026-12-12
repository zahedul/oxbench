//! Lorem Ipsum: placeholder paragraphs, sentences or words, as text or HTML.

#[cfg(test)]
mod tests;

use crate::backend::lorem::{LoremSpec, LoremUnit, format_as_html, format_as_text, generate_lorem};
use eframe::egui;
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::backend::cached::Cached;
use crate::components::card::card_frame;
use crate::components::chip::show_switch;
use crate::components::copy_button::show_copy_text_button;
use crate::components::form::show_row_label;
use crate::components::icon_button::primary_button;
use crate::components::section_title::show_section_title;
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const MIN_BODY_HEIGHT: f32 = 200.0;
const CARD_GAP: f32 = 16.0;
const OPTIONS_SHARE: f32 = 0.34;
const MIN_OPTIONS_WIDTH: f32 = 280.0;
const COUNT_FIELD_HEIGHT: f32 = 40.0;
const GENERATE_HEIGHT: f32 = 38.0;
const LINE_HEIGHT: f32 = 24.0;
const PARAGRAPH_GAP: f32 = 14.0;
/// The output card's title, padding and Copy button, so the text can fill the rest.
const OUTPUT_CHROME_HEIGHT: f32 = 120.0;
const MIN_TEXT_HEIGHT: f32 = 160.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum OutputFormat {
    #[default]
    Text,
    Html,
}

/// The text shown, with its counts, made once per set of options.
struct LoremOutput {
    text: String,
    summary: String,
}

/// The options plus a seed, so the text changes only when asked to.
type OutputKey = (LoremSpec, OutputFormat, u64);

pub struct LoremIpsum {
    spec: LoremSpec,
    format: OutputFormat,
    seed: u64,
    output: Option<Cached<OutputKey, LoremOutput>>,
}

impl Default for LoremIpsum {
    fn default() -> Self {
        Self {
            spec: LoremSpec::default(),
            format: OutputFormat::default(),
            seed: rand::random(),
            output: None,
        }
    }
}

impl LoremIpsum {
    fn refresh_output(&mut self) -> &LoremOutput {
        let key = (self.spec, self.format, self.seed);
        Cached::refresh(&mut self.output, key, |&(spec, format, seed)| {
            build_output(spec, format, seed)
        })
    }

    fn show_options_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Options");
            ui.add_space(4.0);
            let units = LoremUnit::ALL.map(|unit| (unit, unit.label()));
            let unit_before = self.spec.unit;
            show_view_tabs(ui, &mut self.spec.unit, &units);
            if self.spec.unit != unit_before {
                self.spec.count = self.spec.unit.default_count();
            }
            ui.add_space(4.0);
            let label = show_row_label(ui, "Count");
            let max_count = self.spec.unit.max_count();
            let _ = ui
                .add_sized(
                    [ui.available_width(), COUNT_FIELD_HEIGHT],
                    egui::DragValue::new(&mut self.spec.count).range(1..=max_count),
                )
                .labelled_by(label.id);
            ui.add_space(4.0);
            show_switch(
                ui,
                &mut self.spec.should_start_with_lorem,
                "Start with \u{201c}Lorem ipsum\u{2026}\u{201d}",
            );
            let mut is_html = self.format == OutputFormat::Html;
            if show_switch(ui, &mut is_html, "Wrap in <p> tags") {
                self.format = if is_html {
                    OutputFormat::Html
                } else {
                    OutputFormat::Text
                };
            }
            ui.add_space(8.0);
            let generate = primary_button(ui, "Generate");
            if ui
                .add_sized([ui.available_width(), GENERATE_HEIGHT], generate)
                .on_hover_text("Write new placeholder text with these options")
                .clicked()
            {
                self.seed = rand::random();
            }
        });
    }

    fn show_output_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let is_html = self.format == OutputFormat::Html;
        let max_text_height = (ui.available_height() - OUTPUT_CHROME_HEIGHT).max(MIN_TEXT_HEIGHT);
        let output = self.refresh_output();
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "Output");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(&output.summary)
                            .size(12.0)
                            .color(palette.text_weak),
                    );
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("lorem_output")
                .max_height(max_text_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = PARAGRAPH_GAP;
                    if is_html {
                        ui.label(
                            egui::RichText::new(&output.text)
                                .font(mono_font(13.0, Weight::Regular))
                                .line_height(Some(LINE_HEIGHT))
                                .color(palette.text),
                        );
                        return;
                    }
                    for paragraph in output.text.split("\n\n") {
                        ui.label(
                            egui::RichText::new(paragraph)
                                .size(14.0)
                                .line_height(Some(LINE_HEIGHT))
                                .color(palette.text),
                        );
                    }
                });
            ui.add_space(10.0);
            show_copy_text_button(ui, "Copy", &output.text);
        });
    }
}

impl Tool for LoremIpsum {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let options_width =
            ((ui.available_width() - CARD_GAP) * OPTIONS_SHARE).max(MIN_OPTIONS_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(options_width, height), |ui| {
                ui.vertical(|ui| self.show_options_card(ui));
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                ui.vertical(|ui| self.show_output_card(ui));
            });
        });
    }
}

fn build_output(spec: LoremSpec, format: OutputFormat, seed: u64) -> LoremOutput {
    let paragraphs = generate_lorem(spec, &mut StdRng::seed_from_u64(seed));
    let words: usize = paragraphs
        .iter()
        .map(|paragraph| paragraph.split_whitespace().count())
        .sum();
    let characters: usize = paragraphs
        .iter()
        .map(|paragraph| paragraph.chars().count())
        .sum();
    let text = match format {
        OutputFormat::Text => format_as_text(&paragraphs),
        OutputFormat::Html => format_as_html(&paragraphs),
    };
    let summary = format!(
        "{} · {} · {}",
        count_noun(paragraphs.len(), "paragraph", "paragraphs"),
        count_noun(words, "word", "words"),
        count_noun(characters, "character", "characters"),
    );
    LoremOutput { text, summary }
}

fn count_noun(count: usize, singular: &str, plural: &str) -> String {
    let noun = if count == 1 { singular } else { plural };
    format!("{count} {noun}")
}
