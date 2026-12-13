//! Password Generator: passwords and passphrases on the left; a strength check for any
//! password on the right. Everything runs locally.

#[cfg(test)]
mod tests;

use crate::backend::CoreResult;
use crate::backend::password::{
    MAX_WORD_COUNT, MIN_PASSWORD_LENGTH, MIN_WORD_COUNT, PassphraseSpec, PasswordSpec, Strength,
    check_strength, generate_passphrase, generate_password, passphrase_entropy_bits,
    password_entropy_bits,
};
use eframe::egui;

use crate::backend::cached::Cached;
use crate::components::card::card_frame;
use crate::components::chip::show_switch;
use crate::components::copy_button::{show_copy_button, show_copy_text_button};
use crate::components::form::show_row_label;
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::section_title::show_section_title;
use crate::components::slider::show_labelled_slider;
use crate::components::status::{StatusTone, show_status};
use crate::components::strength_meter::show_strength_meter;
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const MIN_BODY_HEIGHT: f32 = 160.0;
/// The slider stops here; longer passwords add nothing a person would notice.
const MAX_SLIDER_LENGTH: usize = 128;
const CARD_GAP: f32 = 16.0;
const OPTIONS_SHARE: f32 = 0.42;
const MIN_OPTIONS_WIDTH: f32 = 300.0;
const HISTORY_LIMIT: usize = 5;
const HISTORY_ROW_HEIGHT: f32 = 46.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Password,
    Passphrase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PassphraseOptions {
    word_count: usize,
    separator: String,
    is_capitalized: bool,
    has_number: bool,
}

impl PassphraseOptions {
    fn spec(&self) -> PassphraseSpec<'_> {
        PassphraseSpec {
            word_count: self.word_count,
            separator: &self.separator,
            is_capitalized: self.is_capitalized,
            has_number: self.has_number,
        }
    }
}

impl Default for PassphraseOptions {
    fn default() -> Self {
        let spec = PassphraseSpec::default();
        Self {
            word_count: spec.word_count,
            separator: spec.separator.to_owned(),
            is_capitalized: spec.is_capitalized,
            has_number: spec.has_number,
        }
    }
}

#[derive(Clone, PartialEq)]
enum GenerateKey {
    Password(PasswordSpec),
    Passphrase(PassphraseOptions),
}

#[derive(Default)]
pub struct PasswordGenerator {
    mode: Mode,
    password: PasswordSpec,
    passphrase: PassphraseOptions,
    generated: Option<Cached<GenerateKey, CoreResult<String>>>,
    generated_strength: Option<Cached<String, Strength>>,
    check_input: String,
    is_check_revealed: bool,
    checked_strength: Option<Cached<String, Strength>>,
    /// Passwords replaced by Generate, newest first. Kept in memory only.
    history: Vec<String>,
}

impl PasswordGenerator {
    fn current_key(&self) -> GenerateKey {
        match self.mode {
            Mode::Password => GenerateKey::Password(self.password),
            Mode::Passphrase => GenerateKey::Passphrase(self.passphrase.clone()),
        }
    }

    fn refresh(&mut self) {
        let key = self.current_key();
        let generated = Cached::refresh(&mut self.generated, key, |key| {
            let mut rng = rand::rng();
            match key {
                GenerateKey::Password(spec) => generate_password(spec, &mut rng),
                GenerateKey::Passphrase(options) => generate_passphrase(&options.spec(), &mut rng),
            }
        });
        if let Ok(password) = generated {
            Cached::refresh(&mut self.generated_strength, password.clone(), |password| {
                check_strength(password)
            });
        }
        if !self.check_input.is_empty() {
            Cached::refresh(
                &mut self.checked_strength,
                self.check_input.clone(),
                |password| check_strength(password),
            );
        }
    }

    fn generated_password(&self) -> Option<&str> {
        match &self.generated.as_ref()?.value {
            Ok(password) => Some(password),
            Err(_) => None,
        }
    }

    fn entropy_bits(&self) -> CoreResult<f64> {
        match self.mode {
            Mode::Password => password_entropy_bits(&self.password),
            Mode::Passphrase => passphrase_entropy_bits(&self.passphrase.spec()),
        }
    }

    fn generate_again(&mut self) {
        if let Some(previous) = self.generated_password().map(str::to_owned) {
            self.history.retain(|earlier| *earlier != previous);
            self.history.insert(0, previous);
            self.history.truncate(HISTORY_LIMIT);
        }
        self.generated = None;
        self.refresh();
    }

    fn show_options_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.0;
            show_section_title(ui, "Options");
            show_view_tabs(
                ui,
                &mut self.mode,
                &[
                    (Mode::Password, "Password"),
                    (Mode::Passphrase, "Passphrase"),
                ],
            );
            match self.mode {
                Mode::Password => show_password_options(ui, &mut self.password),
                Mode::Passphrase => show_passphrase_options(ui, &mut self.passphrase),
            }
        });
    }

    fn show_generated_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let title = match self.mode {
            Mode::Password => "Generated password",
            Mode::Passphrase => "Generated passphrase",
        };
        let text = self.generated_password().unwrap_or_default().to_owned();
        let mut is_generate_clicked = false;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, title);
            ui.add_space(10.0);
            if let Some(Cached {
                value: Err(error), ..
            }) = &self.generated
            {
                show_status(ui, StatusTone::Error, &error.to_string());
            } else {
                show_password_box(ui, &text);
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                is_generate_clicked = ui
                    .add(primary_button(ui, "Generate"))
                    .on_hover_text("Make a new one with these options")
                    .clicked();
                show_copy_button(ui, "Copy", &text);
            });
            ui.add_space(12.0);
            let Some(strength) = self.generated_strength.as_ref().map(|cached| &cached.value)
            else {
                return;
            };
            let entropy = self.entropy_bits().map_or_else(
                |_| String::new(),
                |bits| format!("≈ {bits:.0} bits of entropy"),
            );
            show_strength(ui, strength, &entropy);
        });
        if is_generate_clicked {
            self.generate_again();
        }
    }

    fn show_history_card(&self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "History");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("Cleared when you quit")
                            .size(12.0)
                            .color(palette.text_weak),
                    );
                });
            });
            ui.add_space(8.0);
            if self.history.is_empty() {
                ui.label(
                    egui::RichText::new("Press Generate and the earlier ones appear here.")
                        .color(palette.text_faint),
                );
                return;
            }
            for (index, earlier) in self.history.iter().enumerate() {
                show_history_row(ui, index, earlier);
            }
        });
    }

    fn show_check_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, "Check a password");
            ui.add_space(8.0);
            show_secret_field(
                ui,
                "password_check",
                &mut self.check_input,
                "Type a password to rate it",
                &mut self.is_check_revealed,
            );
            ui.add_space(8.0);
            let strength = self
                .checked_strength
                .as_ref()
                .filter(|cached| !self.check_input.is_empty() && cached.key == self.check_input)
                .map(|cached| &cached.value);
            match strength {
                Some(strength) => show_strength(ui, strength, ""),
                None => {
                    ui.weak("Looks for words, names, dates, keyboard runs and repeats.");
                }
            }
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Checked on this computer; the password goes nowhere.")
                    .size(12.0)
                    .color(palette.text_faint),
            );
        });
    }
}

impl Tool for PasswordGenerator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.refresh();
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let options_width =
            ((ui.available_width() - CARD_GAP) * OPTIONS_SHARE).max(MIN_OPTIONS_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(options_width, height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("password_options")
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = CARD_GAP;
                            self.show_options_card(ui);
                            self.show_check_card(ui);
                        });
                    });
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("password_result")
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = CARD_GAP;
                            self.show_generated_card(ui);
                            self.show_history_card(ui);
                        });
                    });
            });
        });
        // Text typed this frame is rated on the next one, so ask for it straight away.
        let is_check_stale = !self.check_input.is_empty()
            && self
                .checked_strength
                .as_ref()
                .is_none_or(|cached| cached.key != self.check_input);
        if is_check_stale {
            ui.ctx().request_repaint();
        }
    }
}

fn show_password_options(ui: &mut egui::Ui, spec: &mut PasswordSpec) {
    let length = spec.length.to_string();
    show_labelled_slider(
        ui,
        "Length",
        &mut spec.length,
        MIN_PASSWORD_LENGTH..=MAX_SLIDER_LENGTH,
        &length,
    );
    show_switch(ui, &mut spec.has_uppercase, "Uppercase (A–Z)");
    show_switch(ui, &mut spec.has_lowercase, "Lowercase (a–z)");
    show_switch(ui, &mut spec.has_digits, "Numbers (0–9)");
    show_switch(ui, &mut spec.has_symbols, "Symbols (!@#$…)");
    show_switch(
        ui,
        &mut spec.is_excluding_look_alikes,
        "Avoid look-alikes (0 O o 1 l I)",
    );
}

fn show_passphrase_options(ui: &mut egui::Ui, options: &mut PassphraseOptions) {
    let words = options.word_count.to_string();
    show_labelled_slider(
        ui,
        "Words",
        &mut options.word_count,
        MIN_WORD_COUNT..=MAX_WORD_COUNT,
        &words,
    );
    let label = show_row_label(ui, "Separator");
    let _ = ui
        .add(
            egui::TextEdit::singleline(&mut options.separator)
                .align(egui::Align2::LEFT_CENTER)
                .id_salt("passphrase_separator")
                .font(egui::TextStyle::Monospace)
                .desired_width(80.0),
        )
        .labelled_by(label.id);
    show_switch(ui, &mut options.is_capitalized, "Capitalize words");
    show_switch(ui, &mut options.has_number, "Add a digit");
}

fn show_password_box(ui: &mut egui::Ui, text: &str) {
    let palette = Palette::of(ui);
    egui::Frame::default()
        .fill(palette.accent_soft.gamma_multiply(0.5))
        .stroke(egui::Stroke::new(1.0, palette.accent_border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(20, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .font(mono_font(26.0, Weight::Medium))
                        .color(palette.text_strong),
                )
                .wrap_mode(egui::TextWrapMode::Wrap),
            );
        });
}

fn show_history_row(ui: &mut egui::Ui, index: usize, earlier: &str) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), HISTORY_ROW_HEIGHT),
        egui::Sense::hover(),
    );
    if index > 0 {
        ui.painter().hline(
            rect.x_range(),
            rect.top(),
            egui::Stroke::new(1.0, palette.divider),
        );
    }
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("password_history", index))
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    show_copy_text_button(&mut row, &format!("Copy earlier {}", index + 1), earlier);
    row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(earlier)
                    .font(mono_font(14.0, Weight::Regular))
                    .color(palette.text),
            )
            .truncate(),
        );
    });
}

fn show_strength(ui: &mut egui::Ui, strength: &Strength, detail: &str) {
    let palette = Palette::of(ui);
    show_strength_meter(ui, strength.score, strength.label, detail);
    ui.label(
        egui::RichText::new(format!(
            "Cracking it offline at 10,000 guesses a second: {}.",
            strength.crack_time
        ))
        .size(12.0)
        .color(palette.text_faint),
    );
    if let Some(warning) = &strength.warning {
        show_status(ui, StatusTone::Warning, warning);
    }
    for suggestion in &strength.suggestions {
        ui.weak(format!("• {suggestion}"));
    }
}
