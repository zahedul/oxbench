//! Bcrypt: hash a password on the left, check a password against a hash on the right. Both
//! run on a background thread because bcrypt is slow on purpose.

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use crate::backend::CoreResult;
use crate::backend::bcrypt::{
    BcryptParts, DEFAULT_COST, MAX_COST, MAX_PASSWORD_BYTES, MIN_COST, hash_password, is_truncated,
    parse_bcrypt_hash, verify_password,
};
use eframe::egui;
use eframe::egui::text::{LayoutJob, TextFormat};

use crate::backend::tasks::JobSlot;
use crate::components::card::card_frame;
use crate::components::copy_button::show_copy_button;
use crate::components::form::show_row_label;
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::value_list::{ValueRow, show_value_list};
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const CARD_GAP: f32 = 16.0;
const INPUT_SHARE: f32 = 0.45;
const MIN_INPUT_WIDTH: f32 = 320.0;
const FIELD_HEIGHT: f32 = 40.0;
const BUTTON_HEIGHT: f32 = 40.0;
const HASH_FONT_SIZE: f32 = 14.0;
/// A bcrypt salt is 22 characters, written straight after the `$2b$12$` prefix.
const SALT_CHARS: usize = 22;

struct HashOutcome {
    /// The password that was hashed, which the input field may no longer hold.
    password: String,
    hash: CoreResult<String>,
    cost: u32,
    elapsed: Duration,
}

struct VerifyOutcome {
    /// The password and hash that were checked, so a stale answer is not shown after edits.
    inputs: (String, String),
    is_match: CoreResult<bool>,
}

pub struct BcryptTool {
    hash_input: String,
    is_hash_input_revealed: bool,
    cost: usize,
    hash_job: JobSlot<HashOutcome>,
    verify_password: String,
    is_verify_password_revealed: bool,
    verify_hash: String,
    verify_job: JobSlot<VerifyOutcome>,
}

impl Default for BcryptTool {
    fn default() -> Self {
        Self {
            hash_input: String::new(),
            is_hash_input_revealed: false,
            cost: to_usize(DEFAULT_COST),
            hash_job: JobSlot::default(),
            verify_password: String::new(),
            is_verify_password_revealed: false,
            verify_hash: String::new(),
            verify_job: JobSlot::default(),
        }
    }
}

impl BcryptTool {
    fn start_hash(&mut self, ctx: &egui::Context) {
        let password = self.hash_input.clone();
        let cost = u32::try_from(self.cost).unwrap_or(DEFAULT_COST);
        self.hash_job.start(ctx, move || {
            let started = Instant::now();
            let hash = hash_password(&password, cost);
            HashOutcome {
                password,
                hash,
                cost,
                elapsed: started.elapsed(),
            }
        });
    }

    fn start_verify(&mut self, ctx: &egui::Context) {
        let inputs = (self.verify_password.clone(), self.verify_hash.clone());
        self.verify_job.start(ctx, move || {
            let is_match = verify_password(&inputs.0, &inputs.1);
            VerifyOutcome { inputs, is_match }
        });
    }

    /// Copies the hashed password and its hash into the verify card.
    fn check_new_hash(&mut self, password: String, hash: String) {
        self.verify_password = password;
        self.verify_hash = hash;
        self.verify_job = JobSlot::Idle;
    }

    fn show_input_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Hash a password");
            ui.add_space(4.0);
            show_row_label(ui, "Password");
            show_secret_field(
                ui,
                "bcrypt_hash_password",
                &mut self.hash_input,
                "Password",
                &mut self.is_hash_input_revealed,
            );
            if is_truncated(&self.hash_input) {
                show_status(
                    ui,
                    StatusTone::Warning,
                    &format!(
                        "Bcrypt uses only the first {MAX_PASSWORD_BYTES} bytes; the rest is ignored."
                    ),
                );
            }
            ui.add_space(4.0);
            self.show_cost_combo(ui);
            ui.label(
                egui::RichText::new("Each step doubles the time. 10 to 12 suits most sites.")
                    .size(12.0)
                    .color(palette.text_faint),
            );
            ui.add_space(6.0);
            let is_running = self.hash_job.is_running();
            let button = primary_button(ui, "Generate hash");
            if ui
                .add_enabled_ui(!is_running, |ui| {
                    ui.add_sized([ui.available_width(), BUTTON_HEIGHT], button)
                })
                .inner
                .clicked()
            {
                self.start_hash(ui.ctx());
            }
        });
    }

    fn show_cost_combo(&mut self, ui: &mut egui::Ui) {
        let label = show_row_label(ui, "Cost factor (rounds)");
        let combo = egui::ComboBox::from_id_salt("bcrypt_cost")
            .width(ui.available_width())
            .selected_text(describe_cost(self.cost))
            .show_ui(ui, |ui| {
                for cost in to_usize(MIN_COST)..=to_usize(MAX_COST) {
                    ui.selectable_value(&mut self.cost, cost, describe_cost(cost));
                }
            });
        let _ = combo.response.labelled_by(label.id);
    }

    fn show_result_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let mut checked = None;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "Bcrypt hash");
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| match &self.hash_job {
                        JobSlot::Running(_) => {
                            show_tone_pill(ui, "Hashing…", PillTone::Warning);
                        }
                        JobSlot::Finished(outcome) if outcome.hash.is_ok() => {
                            show_tone_pill(ui, "Generated locally", PillTone::Success);
                        }
                        _ => {}
                    },
                );
            });
            ui.add_space(10.0);
            checked = self.show_hash_outcome(ui);
        });
        if let Some((password, hash)) = checked {
            self.check_new_hash(password, hash);
        }
    }

    /// The finished hash and its parts. Returns the password and hash when "Check it" is
    /// clicked.
    fn show_hash_outcome(&self, ui: &mut egui::Ui) -> Option<(String, String)> {
        let outcome = match &self.hash_job {
            JobSlot::Finished(outcome) => outcome,
            JobSlot::Lost => {
                show_status(ui, StatusTone::Error, "Hashing stopped unexpectedly.");
                return None;
            }
            JobSlot::Running(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak("Hashing…");
                });
                return None;
            }
            JobSlot::Idle => {
                ui.weak("Type a password and press Generate hash. Bcrypt is slow on purpose.");
                return None;
            }
        };
        let hash = match &outcome.hash {
            Ok(hash) => hash,
            Err(error) => {
                show_status(ui, StatusTone::Error, &error.to_string());
                return None;
            }
        };
        show_hash_box(ui, hash);
        ui.add_space(10.0);
        let is_check_clicked = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                show_copy_button(ui, "Copy", hash);
                ui.button("Check it")
                    .on_hover_text("Copy the password and hash into Verify")
                    .clicked()
            })
            .inner;
        ui.add_space(8.0);
        if let Ok(parts) = parse_bcrypt_hash(hash) {
            show_value_list(ui, &describe_new_hash(&parts));
        }
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!(
                "Took {} ms at cost {}.",
                outcome.elapsed.as_millis(),
                outcome.cost
            ))
            .size(12.0)
            .color(Palette::of(ui).text_faint),
        );
        is_check_clicked.then(|| (outcome.password.clone(), hash.clone()))
    }

    fn show_verify_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, "Verify");
            ui.add_space(8.0);
            ui.columns(2, |columns| {
                self.show_verify_fields(&mut columns[0]);
                self.show_verify_parts(&mut columns[1]);
            });
        });
    }

    fn show_verify_fields(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 8.0;
        let label = show_row_label(ui, "Hash to check");
        let _ = ui
            .add_sized(
                [ui.available_width(), FIELD_HEIGHT],
                egui::TextEdit::singleline(&mut self.verify_hash)
                    .align(egui::Align2::LEFT_CENTER)
                    .id_salt("bcrypt_verify_hash")
                    .font(egui::TextStyle::Monospace)
                    .hint_text("$2b$12$…")
                    .align(egui::Align2::LEFT_CENTER),
            )
            .labelled_by(label.id);
        show_row_label(ui, "Password");
        show_secret_field(
            ui,
            "bcrypt_verify_password",
            &mut self.verify_password,
            "Password",
            &mut self.is_verify_password_revealed,
        );
        ui.add_space(4.0);
        let is_hash_valid = parse_bcrypt_hash(&self.verify_hash).is_ok();
        let is_running = self.verify_job.is_running();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if ui
                .add_enabled(is_hash_valid && !is_running, egui::Button::new("Verify"))
                .clicked()
            {
                self.start_verify(ui.ctx());
            }
            if is_running {
                ui.spinner();
                ui.weak("Checking…");
            }
            self.show_verify_outcome(ui);
        });
    }

    fn show_verify_parts(&self, ui: &mut egui::Ui) {
        if self.verify_hash.trim().is_empty() {
            ui.weak("Paste a bcrypt hash to see its cost and salt.");
            return;
        }
        match parse_bcrypt_hash(&self.verify_hash) {
            Ok(parts) => show_hash_parts(ui, &parts),
            Err(error) => show_status(ui, StatusTone::Error, &error.to_string()),
        }
    }

    fn show_verify_outcome(&self, ui: &mut egui::Ui) {
        match &self.verify_job {
            JobSlot::Finished(outcome) => {
                let is_current = outcome.inputs.0 == self.verify_password
                    && outcome.inputs.1 == self.verify_hash;
                if !is_current {
                    return;
                }
                match &outcome.is_match {
                    Ok(true) => {
                        show_tone_pill(ui, "Match", PillTone::Success);
                        ui.weak("The password matches this hash.");
                    }
                    Ok(false) => {
                        show_tone_pill(ui, "No match", PillTone::Error);
                        ui.weak("The password does not match.");
                    }
                    Err(error) => show_status(ui, StatusTone::Error, &error.to_string()),
                }
            }
            JobSlot::Lost => show_status(ui, StatusTone::Error, "Checking stopped unexpectedly."),
            JobSlot::Idle | JobSlot::Running(_) => {}
        }
    }
}

impl Tool for BcryptTool {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.hash_job.poll();
        self.verify_job.poll();
        egui::ScrollArea::vertical()
            .id_salt("bcrypt_page")
            .auto_shrink(false)
            .show(ui, |ui| {
                let input_width =
                    ((ui.available_width() - CARD_GAP) * INPUT_SHARE).max(MIN_INPUT_WIDTH);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = CARD_GAP;
                    ui.allocate_ui(egui::vec2(input_width, 0.0), |ui| {
                        ui.vertical(|ui| self.show_input_card(ui));
                    });
                    ui.vertical(|ui| self.show_result_card(ui));
                });
                ui.add_space(CARD_GAP);
                self.show_verify_card(ui);
            });
    }
}

/// The `$2b$12$` prefix, the salt and the digest in their own colours.
fn show_hash_box(ui: &mut egui::Ui, hash: &str) {
    let palette = Palette::of(ui);
    let font = mono_font(HASH_FONT_SIZE, Weight::Medium);
    let prefix_end = hash
        .match_indices('$')
        .nth(2)
        .map_or(0, |(index, _)| index + 1);
    let salt_end = (prefix_end + SALT_CHARS).min(hash.len());
    let mut job = LayoutJob::default();
    for (range, color) in [
        (0..prefix_end, palette.error),
        (prefix_end..salt_end, palette.syntax_key),
        (salt_end..hash.len(), palette.text_strong),
    ] {
        if let Some(part) = hash.get(range) {
            job.append(part, 0.0, TextFormat::simple(font.clone(), color));
        }
    }
    job.wrap.break_anywhere = true;
    egui::Frame::default()
        .fill(palette.accent_soft.gamma_multiply(0.5))
        .stroke(egui::Stroke::new(1.0, palette.accent_border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            job.wrap.max_width = ui.available_width();
            ui.add(egui::Label::new(job).selectable(true));
        });
}

fn describe_new_hash(parts: &BcryptParts) -> Vec<ValueRow> {
    vec![
        ValueRow::new("Algorithm", format!("bcrypt · ${}$", parts.version)).without_copy(),
        ValueRow::new(
            "Cost",
            format!(
                "{} → {} iterations",
                parts.cost,
                group_thousands(1_u64 << parts.cost)
            ),
        )
        .without_copy(),
        ValueRow::new(
            "Salt",
            format!("{} ({} chars)", parts.salt, parts.salt.chars().count()),
        )
        .copying(&parts.salt),
        ValueRow::new(
            "Digest",
            format!("{} chars", parts.checksum.chars().count()),
        )
        .without_copy(),
    ]
}

fn show_hash_parts(ui: &mut egui::Ui, parts: &BcryptParts) {
    let rows = [
        ValueRow::new("Version", format!("${}$", parts.version)).without_copy(),
        ValueRow::new(
            "Cost",
            format!("{} ({} rounds)", parts.cost, 1_u64 << parts.cost),
        )
        .without_copy(),
        ValueRow::new("Salt", &parts.salt),
        ValueRow::new("Checksum", &parts.checksum),
    ];
    show_value_list(ui, &rows);
}

fn describe_cost(cost: usize) -> String {
    if cost == to_usize(DEFAULT_COST) {
        return format!("{cost} (recommended)");
    }
    cost.to_string()
}

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// Costs are at most 31, so the conversion is exact.
fn to_usize(cost: u32) -> usize {
    usize::try_from(cost).unwrap_or(usize::MAX)
}
