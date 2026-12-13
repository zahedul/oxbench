//! The screens shown while the vault is closed: making it, the recovery key shown once,
//! unlocking it, and resetting a forgotten password with the recovery key.

use eframe::egui;

use crate::backend::password::check_strength;
use crate::backend::vault::recovery::RecoveryKey;
use crate::components::copy_button::show_copy_button;
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::status::{StatusTone, show_status};
use crate::components::strength_meter::show_strength_meter;
use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const COLUMN_WIDTH: f32 = 440.0;
const WIDE_COLUMN_WIDTH: f32 = 560.0;
const LOCK_TILE_SIDE: f32 = 56.0;
const RECOVERY_COLUMNS: usize = 4;

#[derive(Default)]
pub struct SetupForm {
    password: String,
    confirmation: String,
    is_revealed: bool,
}

#[derive(Default)]
pub struct UnlockForm {
    password: String,
    is_revealed: bool,
}

#[derive(Default)]
pub struct ResetForm {
    recovery_key: String,
    password: String,
    confirmation: String,
    is_revealed: bool,
}

pub enum LockedAction {
    Unlock(String),
    Forgot,
}

pub enum ResetAction {
    Reset(RecoveryKey, String),
    Invalid(String),
    Back,
}

/// First use: choose the vault password. Returns it once it is confirmed.
pub fn show_setup(
    ui: &mut egui::Ui,
    form: &mut SetupForm,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<String> {
    let mut chosen = None;
    show_centered_column(ui, COLUMN_WIDTH, |ui| {
        show_lock_tile(ui);
        show_heading(ui, "Create your vault");
        show_explanation(
            ui,
            "Choose a password to encrypt the vault. It is never stored or sent anywhere, so \
             pick one you will remember.",
        );
        let label = show_field_label(ui, "Vault password");
        show_secret_field(
            ui,
            "vault_new_password",
            &mut form.password,
            "At least 4 characters",
            &mut form.is_revealed,
        )
        .labelled_by(label);
        if !form.password.is_empty() {
            ui.add_space(8.0);
            let strength = check_strength(&form.password);
            show_strength_meter(ui, strength.score, strength.label, &strength.crack_time);
        }
        ui.add_space(12.0);
        let label = show_field_label(ui, "Type it again");
        let confirmation = show_secret_field(
            ui,
            "vault_confirm_password",
            &mut form.confirmation,
            "The same password",
            &mut form.is_revealed,
        )
        .labelled_by(label);
        let problem = password_problem(&form.password, &form.confirmation);
        ui.add_space(16.0);
        let is_submitted =
            confirmation.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let is_clicked = show_wide_primary(ui, "Create vault", problem.is_none() && !is_working);
        if (is_clicked || is_submitted) && problem.is_none() && !is_working {
            chosen = Some(form.password.clone());
        }
        if let (Some(problem), false) = (problem, form.confirmation.is_empty()) {
            ui.add_space(8.0);
            show_status(ui, StatusTone::Warning, problem);
        }
        show_progress_or_notice(ui, is_working, "Creating the vault…", notice);
        show_security_pills(ui);
    });
    chosen
}

/// Shows the recovery key once. Returns true when the user says it is saved and goes on.
pub fn show_recovery_key(ui: &mut egui::Ui, key: &RecoveryKey, has_saved_it: &mut bool) -> bool {
    let mut is_done = false;
    show_centered_column(ui, WIDE_COLUMN_WIDTH, |ui| {
        show_heading(ui, "Save your recovery key");
        show_explanation(
            ui,
            "If you forget the vault password, these 24 words are the only way back in. Write \
             them down or keep them in another password manager. Oxbench won't show them again.",
        );
        show_recovery_words(ui, key);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let words: Vec<&str> = key.words().collect();
            show_copy_button(ui, "Copy words", &words.join(" "));
        });
        ui.add_space(12.0);
        ui.checkbox(has_saved_it, "I've saved the recovery key somewhere safe");
        ui.add_space(12.0);
        is_done = show_wide_primary(ui, "Open vault", *has_saved_it);
    });
    is_done
}

/// The locked vault, as designed: padlock, password, Unlock vault, and the security pills.
pub fn show_locked(
    ui: &mut egui::Ui,
    form: &mut UnlockForm,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<LockedAction> {
    let mut action = None;
    show_centered_column(ui, COLUMN_WIDTH, |ui| {
        show_lock_tile(ui);
        show_heading(ui, "Vault is locked");
        show_explanation(
            ui,
            "Enter your master password to open it. It is never stored or sent anywhere.",
        );
        let label = show_field_label(ui, "Master password");
        let field = show_secret_field(
            ui,
            "vault_password",
            &mut form.password,
            "Vault password",
            &mut form.is_revealed,
        )
        .labelled_by(label);
        if !is_working && form.password.is_empty() && !field.has_focus() && notice.is_none() {
            field.request_focus();
        }
        let is_submitted =
            field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        ui.add_space(14.0);
        let can_unlock = !form.password.is_empty() && !is_working;
        if (show_wide_primary(ui, "Unlock vault", can_unlock) || is_submitted) && can_unlock {
            action = Some(LockedAction::Unlock(std::mem::take(&mut form.password)));
        }
        show_progress_or_notice(ui, is_working, "Unlocking…", notice);
        show_security_pills(ui);
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Forgot it? Only your recovery key can restore the vault. Oxbench cannot reset it.");
                if ui.link("Use the recovery key").clicked() {
                    action = Some(LockedAction::Forgot);
                }
            });
        });
    });
    action
}

/// Resets a forgotten password with the recovery key.
pub fn show_reset(
    ui: &mut egui::Ui,
    form: &mut ResetForm,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<ResetAction> {
    let mut action = None;
    show_centered_column(ui, WIDE_COLUMN_WIDTH, |ui| {
        show_heading(ui, "Reset the vault password");
        show_explanation(
            ui,
            "Type or paste the 24-word recovery key, then choose a new password.",
        );
        let label = show_field_label(ui, "Recovery key");
        let recovery_field = ui.add(
            egui::TextEdit::multiline(&mut form.recovery_key)
                .id_salt("vault_recovery_key")
                .font(egui::TextStyle::Monospace)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("24 words separated by spaces"),
        );
        let _ = recovery_field.labelled_by(label);
        ui.add_space(12.0);
        let label = show_field_label(ui, "New password");
        let _ = show_secret_field(
            ui,
            "vault_reset_password",
            &mut form.password,
            "New vault password",
            &mut form.is_revealed,
        )
        .labelled_by(label);
        ui.add_space(8.0);
        let label = show_field_label(ui, "Type it again");
        let _ = show_secret_field(
            ui,
            "vault_reset_confirm",
            &mut form.confirmation,
            "The same password",
            &mut form.is_revealed,
        )
        .labelled_by(label);
        let problem = password_problem(&form.password, &form.confirmation);
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let can_reset =
                problem.is_none() && !form.recovery_key.trim().is_empty() && !is_working;
            if ui
                .add_enabled(can_reset, primary_button(ui, "Reset password"))
                .clicked()
            {
                action = Some(match RecoveryKey::parse(&form.recovery_key) {
                    Ok(key) => ResetAction::Reset(key, form.password.clone()),
                    Err(error) => ResetAction::Invalid(error.to_string()),
                });
            }
            if ui.button("Back").clicked() {
                action = Some(ResetAction::Back);
            }
        });
        if let (Some(problem), false) = (problem, form.confirmation.is_empty()) {
            ui.add_space(8.0);
            show_status(ui, StatusTone::Warning, problem);
        }
        show_progress_or_notice(ui, is_working, "Checking the recovery key…", notice);
    });
    action
}

/// Why `password` can't be used yet, if it can't.
/// Short passwords are allowed on purpose; the strength meter shows how weak one is.
const MIN_PASSWORD_CHARS: usize = 4;

fn password_problem(password: &str, confirmation: &str) -> Option<&'static str> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Some("Use at least 4 characters.");
    }
    if password != confirmation {
        return Some("The two passwords don't match.");
    }
    None
}

fn show_centered_column(ui: &mut egui::Ui, width: f32, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::ScrollArea::vertical()
        .id_salt("vault_lock_screen")
        .auto_shrink(false)
        .show(ui, |ui| {
            let top_space = (ui.available_height() * 0.12).clamp(12.0, 90.0);
            ui.add_space(top_space);
            let width = width.min(ui.available_width());
            let left = ((ui.available_width() - width) / 2.0).max(0.0);
            ui.horizontal(|ui| {
                ui.add_space(left);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    add_contents(ui);
                });
            });
        });
}

fn show_lock_tile(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(LOCK_TILE_SIDE, LOCK_TILE_SIDE),
            egui::Sense::hover(),
        );
        ui.painter().rect(
            rect,
            14,
            palette.accent_soft,
            egui::Stroke::new(1.0, palette.accent_border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icons::LOCK,
            icon_font(26.0),
            palette.accent_text,
        );
    });
    ui.add_space(14.0);
}

fn show_heading(ui: &mut egui::Ui, text: &str) {
    let palette = Palette::of(ui);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new(text)
                .font(text_font(19.0, Weight::Bold))
                .color(palette.text_strong),
        );
    });
    ui.add_space(6.0);
}

fn show_explanation(ui: &mut egui::Ui, text: &str) {
    let palette = Palette::of(ui);
    ui.vertical_centered(|ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(text_font(13.0, Weight::Regular))
                    .color(palette.text_weak),
            )
            .wrap(),
        );
    });
    ui.add_space(18.0);
}

/// A field's visible label. Returns its id, so the field can be named after it for screen readers.
fn show_field_label(ui: &mut egui::Ui, text: &str) -> egui::Id {
    let palette = Palette::of(ui);
    let label = ui.label(
        egui::RichText::new(text)
            .font(text_font(13.0, Weight::Semibold))
            .color(palette.text_strong),
    );
    ui.add_space(4.0);
    label.id
}

fn show_wide_primary(ui: &mut egui::Ui, label: &str, is_enabled: bool) -> bool {
    let button = primary_button(ui, label).min_size(egui::vec2(ui.available_width(), 38.0));
    ui.add_enabled(is_enabled, button).clicked()
}

fn show_progress_or_notice(
    ui: &mut egui::Ui,
    is_working: bool,
    working: &str,
    notice: Option<&(StatusTone, String)>,
) {
    if is_working {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.weak(working);
        });
        return;
    }
    if let Some((tone, message)) = notice {
        ui.add_space(10.0);
        show_status(ui, *tone, message);
    }
}

fn show_security_pills(ui: &mut egui::Ui) {
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.horizontal(|ui| {
            // Centres the row: egui can't centre a horizontal layout of unknown width.
            let pills_width = 330.0;
            ui.add_space(((ui.available_width() - pills_width) / 2.0).max(0.0));
            ui.spacing_mut().item_spacing.x = 8.0;
            show_tone_pill(ui, "AES-256-GCM", PillTone::Accent);
            show_tone_pill(ui, "Argon2id", PillTone::Accent);
            show_tone_pill(ui, "0 network calls", PillTone::Success);
        });
    });
}

fn show_recovery_words(ui: &mut egui::Ui, key: &RecoveryKey) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("vault_recovery_words")
                .num_columns(RECOVERY_COLUMNS)
                .spacing(egui::vec2(18.0, 8.0))
                .show(ui, |ui| {
                    for (index, word) in key.words().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{:>2}", index + 1))
                                    .font(mono_font(11.0, Weight::Regular))
                                    .color(palette.text_faint),
                            );
                            ui.label(
                                egui::RichText::new(word)
                                    .font(mono_font(13.5, Weight::Medium))
                                    .color(palette.text_strong),
                            );
                        });
                        if (index + 1) % RECOVERY_COLUMNS == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::password_problem;

    #[test]
    fn four_characters_is_enough_when_both_match() {
        assert_eq!(
            password_problem("abc", "abc"),
            Some("Use at least 4 characters.")
        );
        assert_eq!(password_problem("abcd", "abcd"), None);
        assert!(password_problem("abcd", "abce").is_some());
    }
}
