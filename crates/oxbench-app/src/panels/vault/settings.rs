//! Vault settings, as designed: the sections on the left, the chosen one on the right. Changing
//! the master password asks for the current one first; the slow key work runs in the tool.

use eframe::egui;

use super::lock_screens::{MIN_PASSWORD_CHARS, password_problem};
use super::setup_wizard::{
    show_label_row, show_progress_or_notice, show_strength_bar, show_stronger_checklist,
    show_two_columns, show_warning_box, small_text, tall_button,
};
use crate::backend::password::check_strength;
use crate::backend::vault::entries::VaultSettings;
use crate::components::card::card_frame;
use crate::components::chip::show_bare_switch;
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::status::StatusTone;
use crate::style::fonts::{Weight, icon_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const NAV_CARD_WIDTH: f32 = 270.0;
const CARD_GAP: f32 = 14.0;
const FOOTER_HEIGHT: f32 = 44.0;
/// The fields' share of the width; the checklist beside them needs room on this narrower card.
const FIELDS_SHARE: f32 = 0.55;
const FIELD_GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Section {
    MasterPassword,
    AutoLock,
}

impl Section {
    const ALL: [Self; 2] = [Self::MasterPassword, Self::AutoLock];

    const fn label(self) -> &'static str {
        match self {
            Self::MasterPassword => "Master password",
            Self::AutoLock => "Auto-lock",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::MasterPassword => icons::KEY,
            Self::AutoLock => icons::CLOCK,
        }
    }
}

#[derive(Default)]
pub struct PasswordChangeForm {
    current: String,
    password: String,
    confirmation: String,
    is_current_revealed: bool,
    is_revealed: bool,
}

pub struct SettingsPage {
    section: Section,
    form: PasswordChangeForm,
}

impl SettingsPage {
    pub fn new(section: Section) -> Self {
        Self {
            section,
            form: PasswordChangeForm::default(),
        }
    }
}

pub enum SettingsAction {
    Back,
    ChangePassword { current: String, new: String },
    SetAutoLock(bool),
}

pub fn show_settings(
    ui: &mut egui::Ui,
    page: &mut SettingsPage,
    settings: VaultSettings,
    item_count: usize,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<SettingsAction> {
    let palette = Palette::of(ui);
    let mut action = None;
    let height = ui.available_height().max(420.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CARD_GAP;
        ui.allocate_ui_with_layout(
            egui::vec2(NAV_CARD_WIDTH, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                card_frame(&palette).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if show_navigation(ui, &mut page.section, is_working) {
                        action = Some(SettingsAction::Back);
                    }
                });
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                card_frame(&palette).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    let section_action = match page.section {
                        Section::MasterPassword => {
                            show_password_change(ui, &mut page.form, item_count, is_working, notice)
                        }
                        Section::AutoLock => show_auto_lock(ui, settings, notice),
                    };
                    if section_action.is_some() {
                        action = section_action;
                    }
                });
            },
        );
    });
    action
}

/// The section list. Returns true when "Back to vault" is clicked.
fn show_navigation(ui: &mut egui::Ui, section: &mut Section, is_working: bool) -> bool {
    let palette = Palette::of(ui);
    ui.label(
        egui::RichText::new("Vault settings")
            .font(text_font(14.0, Weight::Semibold))
            .color(palette.text_strong),
    );
    ui.add_space(2.0);
    let back = egui::Button::new(
        egui::RichText::new("‹  Back to vault")
            .font(text_font(13.0, Weight::Medium))
            .color(palette.accent_text),
    )
    .frame(false);
    let is_back = ui.add_enabled(!is_working, back).clicked();
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    for candidate in Section::ALL {
        let is_selected = *section == candidate;
        if show_nav_row(ui, candidate, is_selected) && !is_working {
            *section = candidate;
        }
    }
    is_back
}

fn show_nav_row(ui: &mut egui::Ui, section: Section, is_selected: bool) -> bool {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, section.label())
    });
    let painter = ui.painter();
    if is_selected {
        painter.rect(
            rect,
            10,
            palette.accent_soft,
            egui::Stroke::new(1.0, palette.accent_border),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, 10, palette.hover_tint);
    }
    let icon_color = if is_selected {
        palette.accent_text
    } else {
        palette.text_weak
    };
    painter.text(
        rect.left_center() + egui::vec2(20.0, 0.0),
        egui::Align2::CENTER_CENTER,
        section.icon(),
        icon_font(15.0),
        icon_color,
    );
    let weight = if is_selected {
        Weight::Semibold
    } else {
        Weight::Medium
    };
    painter.text(
        rect.left_center() + egui::vec2(40.0, 0.0),
        egui::Align2::LEFT_CENTER,
        section.label(),
        text_font(14.0, weight),
        palette.text_strong,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn show_section_heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let palette = Palette::of(ui);
    ui.label(
        egui::RichText::new(title)
            .font(text_font(20.0, Weight::Bold))
            .color(palette.text_strong),
    );
    ui.label(
        egui::RichText::new(subtitle)
            .font(text_font(13.0, Weight::Regular))
            .color(palette.text_weak),
    );
    ui.add_space(18.0);
}

/// Why the new password can't be used yet, if it can't.
fn change_problem(form: &PasswordChangeForm) -> Option<&'static str> {
    if form.current.is_empty() {
        return Some("Type your current password.");
    }
    if let Some(problem) = password_problem(&form.password, &form.confirmation) {
        return Some(problem);
    }
    if form.password == form.current {
        return Some("The new password is the same as the current one.");
    }
    None
}

fn show_password_change(
    ui: &mut egui::Ui,
    form: &mut PasswordChangeForm,
    item_count: usize,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<SettingsAction> {
    let mut action = None;
    show_section_heading(
        ui,
        "Change master password",
        "Your items are re-encrypted with the new password. Nothing leaves this device.",
    );
    show_two_columns(
        ui,
        FIELDS_SHARE,
        form,
        show_password_change_fields,
        |ui, form| {
            let strength = check_strength(&form.password);
            show_stronger_checklist(ui, &form.password, &strength);
            ui.add_space(14.0);
            let items = if item_count == 1 {
                "1 item".to_owned()
            } else {
                format!("{item_count} items")
            };
            show_warning_box(
                ui,
                Some("Do not close Oxbench while it works."),
                &format!("Re-encrypting {items} takes a few seconds."),
            );
        },
    );
    show_progress_or_notice(ui, is_working, "Changing the password…", notice);
    ui.add_space((ui.available_height() - FOOTER_HEIGHT).max(16.0));
    let can_change = change_problem(form).is_none() && !is_working;
    let (is_cancelled, is_changed) = egui::Sides::new().show(
        ui,
        |ui| ui.add_enabled(!is_working, tall_button("Cancel")).clicked(),
        |ui| {
            let button = primary_button(ui, "Change password").min_size(egui::vec2(0.0, 40.0));
            ui.add_enabled(can_change, button).clicked()
        },
    );
    if is_cancelled {
        action = Some(SettingsAction::Back);
    }
    if is_changed {
        action = Some(SettingsAction::ChangePassword {
            current: form.current.clone(),
            new: form.password.clone(),
        });
    }
    action
}

fn show_password_change_fields(ui: &mut egui::Ui, form: &mut PasswordChangeForm) {
    let palette = Palette::of(ui);
    let label = show_label_row(ui, "Current password", |_| {});
    show_secret_field(
        ui,
        "vault_current_password",
        &mut form.current,
        "Current password",
        &mut form.is_current_revealed,
    )
    .labelled_by(label);
    ui.add_space(FIELD_GAP);
    let label = show_label_row(ui, "New password", |ui| {
        ui.label(small_text(
            &format!("At least {MIN_PASSWORD_CHARS} characters"),
            palette.text_weak,
        ));
    });
    show_secret_field(
        ui,
        "vault_changed_password",
        &mut form.password,
        "New password",
        &mut form.is_revealed,
    )
    .labelled_by(label);
    if !form.password.is_empty() {
        ui.add_space(8.0);
        show_strength_bar(ui, &check_strength(&form.password));
    }
    ui.add_space(FIELD_GAP);
    let is_matching = !form.confirmation.is_empty() && form.confirmation == form.password;
    let label = show_label_row(ui, "Confirm new password", |ui| {
        if is_matching {
            ui.label(small_text("Matches", palette.success_text));
        } else if !form.confirmation.is_empty() {
            ui.label(small_text("Doesn't match yet", palette.error));
        }
    });
    show_secret_field(
        ui,
        "vault_confirm_changed_password",
        &mut form.confirmation,
        "The same password",
        &mut form.is_revealed,
    )
    .labelled_by(label);
    if !form.password.is_empty() && form.password == form.current {
        ui.add_space(8.0);
        ui.label(small_text(
            "The new password is the same as the current one.",
            palette.error,
        ));
    }
}

fn show_auto_lock(
    ui: &mut egui::Ui,
    settings: VaultSettings,
    notice: Option<&(StatusTone, String)>,
) -> Option<SettingsAction> {
    let palette = Palette::of(ui);
    let mut action = None;
    show_section_heading(
        ui,
        "Auto-lock",
        "An open vault locks itself, so it doesn't stay on screen when you step away.",
    );
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(12)
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(560.0));
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            egui::RichText::new("Auto-lock after 5 minutes")
                                .font(text_font(14.0, Weight::Semibold))
                                .color(palette.text_strong),
                        );
                        ui.label(small_text(
                            "Also locks when the window loses focus",
                            palette.text_weak,
                        ));
                    });
                },
                |ui| {
                    let mut is_on = settings.should_auto_lock;
                    if show_bare_switch(ui, &mut is_on, "Lock automatically") {
                        action = Some(SettingsAction::SetAutoLock(is_on));
                    }
                },
            );
        });
    show_progress_or_notice(ui, false, "", notice);
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(current: &str, password: &str, confirmation: &str) -> PasswordChangeForm {
        PasswordChangeForm {
            current: current.to_owned(),
            password: password.to_owned(),
            confirmation: confirmation.to_owned(),
            ..PasswordChangeForm::default()
        }
    }

    #[test]
    fn a_new_password_needs_the_current_one_a_match_and_a_change() {
        assert!(change_problem(&form("", "fresh-one", "fresh-one")).is_some());
        assert!(change_problem(&form("old-one", "fresh-one", "fresh-two")).is_some());
        assert!(change_problem(&form("same", "same", "same")).is_some());
        assert!(change_problem(&form("old-one", "fresh-one", "fresh-one")).is_none());
    }
}
