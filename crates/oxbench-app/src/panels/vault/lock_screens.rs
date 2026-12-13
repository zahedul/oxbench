//! The screens shown while the vault is locked: unlocking it, and resetting a forgotten password
//! with the recovery key. Making a new vault lives in `setup_wizard`.

use eframe::egui;

use crate::backend::vault::recovery::RecoveryKey;
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::status::{StatusTone, show_status};
use crate::style::fonts::{Weight, icon_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const COLUMN_WIDTH: f32 = 440.0;
const WIDE_COLUMN_WIDTH: f32 = 560.0;
const LOCK_TILE_SIDE: f32 = 56.0;
const BUTTON_HEIGHT: f32 = 44.0;
const FIELD_HEIGHT: f32 = 44.0;
const MIN_TOP_SPACE: f32 = 24.0;
const BUTTON_GAP: f32 = 8.0;
const RECOVERY_BUTTON_WIDTH: f32 = 150.0;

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
        ui.add_space(18.0);
        let can_unlock = !form.password.is_empty() && !is_working;
        let (is_unlock_clicked, is_forgot_clicked) = show_unlock_buttons(ui, can_unlock);
        if (is_unlock_clicked || is_submitted) && can_unlock {
            action = Some(LockedAction::Unlock(std::mem::take(&mut form.password)));
        }
        if is_forgot_clicked {
            action = Some(LockedAction::Forgot);
        }
        show_progress_or_notice(ui, is_working, "Unlocking…", notice);
        show_security_pills(ui);
        ui.add_space(20.0);
        show_explanation(
            ui,
            "Forgot it? Only your recovery key can restore the vault. Oxbench cannot reset it.",
        );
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
            "Type or paste the 24-character recovery key, then choose a new password.",
        );
        let label = show_field_label(ui, "Recovery key");
        let recovery_field = ui.add(
            egui::TextEdit::multiline(&mut form.recovery_key)
                .id_salt("vault_recovery_key")
                .font(egui::TextStyle::Monospace)
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .hint_text("K7QM-2VXP-9LDA-…"),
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

/// Short passwords are allowed on purpose; the strength meter shows how weak one is.
pub const MIN_PASSWORD_CHARS: usize = 4;

/// Why `password` can't be used yet, if it can't.
pub fn password_problem(password: &str, confirmation: &str) -> Option<&'static str> {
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
            // egui learns the column's height only by drawing it, so centre on last frame's.
            let height_id = ui.scope_id().with("lock_column_height");
            let last_height: f32 = ui.data(|data| data.get_temp(height_id)).unwrap_or(0.0);
            let top_space = ((ui.available_height() - last_height) / 2.0).max(MIN_TOP_SPACE);
            ui.add_space(top_space);
            let width = width.min(ui.available_width());
            let left = ((ui.available_width() - width) / 2.0).max(0.0);
            let height = ui
                .horizontal(|ui| {
                    ui.add_space(left);
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.spacing_mut().interact_size.y = FIELD_HEIGHT;
                        add_contents(ui);
                    })
                    .response
                    .rect
                    .height()
                })
                .inner;
            if (height - last_height).abs() > 0.5 {
                ui.data_mut(|data| data.insert_temp(height_id, height));
                ui.ctx().request_repaint();
            }
        });
}

fn show_lock_tile(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(LOCK_TILE_SIDE, LOCK_TILE_SIDE),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(rect, 14, palette.accent_soft);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icons::VAULT,
            icon_font(26.0),
            palette.accent_text,
        );
    });
    ui.add_space(22.0);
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
    ui.add_space(8.0);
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
    ui.add_space(26.0);
}

/// A field's visible label. Returns its id, so the field can be named after it for screen readers.
fn show_field_label(ui: &mut egui::Ui, text: &str) -> egui::Id {
    let palette = Palette::of(ui);
    let label = ui.label(
        egui::RichText::new(text)
            .font(text_font(13.0, Weight::Semibold))
            .color(palette.text_strong),
    );
    ui.add_space(6.0);
    label.id
}

/// Unlock, filling the row, and "Use recovery key" beside it. Returns which was clicked.
fn show_unlock_buttons(ui: &mut egui::Ui, can_unlock: bool) -> (bool, bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        let unlock_width = ui.available_width() - RECOVERY_BUTTON_WIDTH - BUTTON_GAP;
        let unlock = primary_button(ui, "Unlock vault");
        let is_unlock_clicked =
            show_centered_button(ui, unlock_width, unlock, can_unlock).clicked();
        let recovery = egui::Button::new("Use recovery key").wrap_mode(egui::TextWrapMode::Extend);
        let is_forgot_clicked =
            show_centered_button(ui, RECOVERY_BUTTON_WIDTH, recovery, true).clicked();
        (is_unlock_clicked, is_forgot_clicked)
    })
    .inner
}

/// A button `width` wide with its text in the middle. A button lines its text up with the
/// layout around it, so it gets a centred layout of its own.
fn show_centered_button(
    ui: &mut egui::Ui,
    width: f32,
    button: egui::Button<'_>,
    is_enabled: bool,
) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(width, BUTTON_HEIGHT),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.add_enabled(
                is_enabled,
                button.min_size(egui::vec2(width, BUTTON_HEIGHT)),
            )
        },
    )
    .inner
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
    ui.add_space(26.0);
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

#[cfg(test)]
mod tests {
    use super::password_problem;

    #[test]
    fn four_characters_is_enough_when_both_match() {
        let (three, four, other_four) = ("abc", "abcd", "abce");
        assert_eq!(
            password_problem(three, three),
            Some("Use at least 4 characters.")
        );
        assert_eq!(password_problem(four, four), None);
        assert!(password_problem(four, other_four).is_some());
    }
}
