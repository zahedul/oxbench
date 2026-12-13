//! Vault settings, as designed: the sections on the left, the chosen one on the right. Changing
//! the master password or the recovery key asks for the current password first; the slow key
//! work runs in the tool, and a new recovery key is only kept once the user has typed it back.

use eframe::egui;

use super::lock_screens::{MIN_PASSWORD_CHARS, password_problem};
use super::setup_wizard::{
    RecoveryForm, show_key_advice, show_key_and_confirmation, show_label_row,
    show_progress_or_notice, show_strength_bar, show_stronger_checklist, show_two_columns,
    show_warning_box, small_text, tall_button,
};
use crate::backend::password::check_strength;
use crate::backend::save_file::SaveOutcome;
use crate::backend::vault::entries::{AUTO_LOCK_CHOICES, VaultSettings};
use crate::backend::vault::recovery::RecoveryKey;
use crate::backend::vault::sealed::UnlockedVault;
use crate::components::card::card_frame;
use crate::components::chip::show_bare_switch;
use crate::components::icon_button::primary_button;
use crate::components::input_row::show_secret_field;
use crate::components::status::StatusTone;
use crate::style::fonts::{Weight, icon_font, text_font};
use crate::style::icons;
use crate::style::layout::SIDE_LIST_FROM;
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
    RecoveryKey,
    Backup,
}

impl Section {
    const ALL: [Self; 4] = [
        Self::MasterPassword,
        Self::AutoLock,
        Self::RecoveryKey,
        Self::Backup,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::MasterPassword => "Master password",
            Self::AutoLock => "Auto-lock",
            Self::RecoveryKey => "Recovery key",
            Self::Backup => "Backup and export",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::MasterPassword => icons::KEY,
            Self::AutoLock => icons::CLOCK,
            Self::RecoveryKey => icons::VAULT,
            Self::Backup => icons::FILE_TEXT,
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
    should_replace_recovery_key: bool,
}

#[derive(Default)]
struct KeyRequestForm {
    password: String,
    is_revealed: bool,
}

/// New keys made in memory, waiting for the user to save the new recovery key. Nothing is
/// written until they type its end back, so leaving keeps the old password and key.
pub struct PendingKeys {
    pub vault: UnlockedVault,
    pub recovery_key: RecoveryKey,
    pub is_password_changed: bool,
    form: RecoveryForm,
}

impl PendingKeys {
    pub fn new(vault: UnlockedVault, recovery_key: RecoveryKey, is_password_changed: bool) -> Self {
        Self {
            vault,
            recovery_key,
            is_password_changed,
            form: RecoveryForm::default(),
        }
    }
}

pub struct SettingsPage {
    section: Section,
    form: PasswordChangeForm,
    key_request: KeyRequestForm,
    pub(super) pending: Option<Box<PendingKeys>>,
}

impl SettingsPage {
    pub fn new(section: Section) -> Self {
        Self {
            section,
            form: PasswordChangeForm::default(),
            key_request: KeyRequestForm::default(),
            pending: None,
        }
    }
}

pub enum SettingsAction {
    Back,
    ChangePassword {
        current: String,
        new: String,
        should_replace_recovery_key: bool,
    },
    ReplaceRecoveryKey {
        password: String,
    },
    KeepNewKeys,
    DiscardNewKeys,
    SavedKeyFile(SaveOutcome),
    ExportBackup,
    SetAutoLock(bool),
    SetAutoLockMinutes(u32),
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
    let is_busy = is_working || page.pending.is_some();
    let has_side_list = ui.available_width() >= SIDE_LIST_FROM;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CARD_GAP;
        if has_side_list {
            ui.allocate_ui_with_layout(
                egui::vec2(NAV_CARD_WIDTH, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    card_frame(&palette).show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        if show_navigation(ui, &mut page.section, is_busy) {
                            action = Some(SettingsAction::Back);
                        }
                    });
                },
            );
        }
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                card_frame(&palette).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    if !has_side_list {
                        if show_section_tabs(ui, &mut page.section, is_busy) {
                            action = Some(SettingsAction::Back);
                        }
                        ui.add_space(18.0);
                    }
                    // A section can be taller than a short window; it scrolls rather than
                    // pushing its buttons out of reach.
                    egui::ScrollArea::vertical()
                        .id_salt("vault_settings_section")
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            let section_action = if let Some(pending) = &mut page.pending {
                                show_new_recovery_key(ui, pending, notice)
                            } else {
                                match page.section {
                                    Section::MasterPassword => show_password_change(
                                        ui,
                                        &mut page.form,
                                        item_count,
                                        is_working,
                                        notice,
                                    ),
                                    Section::AutoLock => show_auto_lock(ui, settings, notice),
                                    Section::RecoveryKey => show_recovery_key_request(
                                        ui,
                                        &mut page.key_request,
                                        is_working,
                                        notice,
                                    ),
                                    Section::Backup => show_backup(ui, item_count, notice),
                                }
                            };
                            if section_action.is_some() {
                                action = section_action;
                            }
                        });
                });
            },
        );
    });
    action
}

/// The sections as a row of tabs above the page, for a window too narrow for the side list.
/// Returns true when "Back to vault" is clicked.
fn show_section_tabs(ui: &mut egui::Ui, section: &mut Section, is_working: bool) -> bool {
    let palette = Palette::of(ui);
    let mut is_back = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let back = egui::Button::new(
            egui::RichText::new("‹  Back to vault")
                .font(text_font(13.0, Weight::Medium))
                .color(palette.accent_text),
        )
        .frame(false);
        is_back = ui.add_enabled(!is_working, back).clicked();
        ui.add_space(6.0);
        for candidate in Section::ALL {
            let tab = egui::Button::selectable(*section == candidate, candidate.label());
            if ui.add_enabled(!is_working, tab).clicked() {
                *section = candidate;
            }
        }
    });
    is_back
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
            should_replace_recovery_key: form.should_replace_recovery_key,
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
    ui.add_space(14.0);
    ui.checkbox(
        &mut form.should_replace_recovery_key,
        egui::RichText::new("Also create a new recovery key")
            .font(text_font(13.5, Weight::Medium))
            .color(palette.text_strong),
    );
    ui.horizontal(|ui| {
        ui.add_space(26.0);
        ui.add(
            egui::Label::new(small_text(
                "Recommended if you think the old one was seen by someone else. The old key \
                 stops working.",
                palette.text_weak,
            ))
            .wrap(),
        );
    });
}

fn show_recovery_key_request(
    ui: &mut egui::Ui,
    form: &mut KeyRequestForm,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<SettingsAction> {
    let mut action = None;
    show_section_heading(
        ui,
        "Recovery key",
        "Make a new one if you think the old key was seen by someone else.",
    );
    show_two_columns(
        ui,
        FIELDS_SHARE,
        form,
        |ui, form| {
            let label = show_label_row(ui, "Current password", |_| {});
            show_secret_field(
                ui,
                "vault_key_request_password",
                &mut form.password,
                "Current password",
                &mut form.is_revealed,
            )
            .labelled_by(label);
        },
        |ui, _| {
            show_warning_box(
                ui,
                Some("The old key stops working."),
                "You'll see the new one once, and it is kept only after you type back its last \
                 4 characters.",
            );
        },
    );
    show_progress_or_notice(ui, is_working, "Making a new recovery key…", notice);
    ui.add_space((ui.available_height() - FOOTER_HEIGHT).max(16.0));
    let can_request = !form.password.is_empty() && !is_working;
    let (is_cancelled, is_requested) = egui::Sides::new().show(
        ui,
        |ui| ui.add_enabled(!is_working, tall_button("Cancel")).clicked(),
        |ui| {
            let button =
                primary_button(ui, "Create new recovery key").min_size(egui::vec2(0.0, 40.0));
            ui.add_enabled(can_request, button).clicked()
        },
    );
    if is_cancelled {
        action = Some(SettingsAction::Back);
    }
    if is_requested {
        action = Some(SettingsAction::ReplaceRecoveryKey {
            password: form.password.clone(),
        });
    }
    action
}

fn show_new_recovery_key(
    ui: &mut egui::Ui,
    pending: &mut PendingKeys,
    notice: Option<&(StatusTone, String)>,
) -> Option<SettingsAction> {
    let mut action = None;
    show_section_heading(
        ui,
        "Save your new recovery key",
        "Do this now. You will not be able to see it again.",
    );
    let key = &pending.recovery_key;
    show_two_columns(
        ui,
        FIELDS_SHARE,
        &mut pending.form,
        |ui, form| {
            if let Some(saved) = show_key_and_confirmation(ui, key, form) {
                action = Some(SettingsAction::SavedKeyFile(saved));
            }
        },
        |ui, _| show_key_advice(ui),
    );
    show_progress_or_notice(ui, false, "", notice);
    ui.add_space((ui.available_height() - FOOTER_HEIGHT).max(16.0));
    let can_keep = pending.form.is_confirmed(key);
    let keep_label = if pending.is_password_changed {
        "Change password and key"
    } else {
        "Use the new key"
    };
    let (is_discarded, is_kept) = egui::Sides::new().show(
        ui,
        |ui| {
            ui.add(tall_button("Cancel"))
                .on_hover_text("Leave everything as it was")
                .clicked()
        },
        |ui| {
            let button = primary_button(ui, keep_label).min_size(egui::vec2(0.0, 40.0));
            ui.add_enabled(can_keep, button)
                .on_disabled_hover_text("Type the last 4 characters of the key first")
                .clicked()
        },
    );
    if is_discarded {
        action = Some(SettingsAction::DiscardNewKeys);
    }
    if is_kept {
        action = Some(SettingsAction::KeepNewKeys);
    }
    action
}

fn show_backup(
    ui: &mut egui::Ui,
    item_count: usize,
    notice: Option<&(StatusTone, String)>,
) -> Option<SettingsAction> {
    let palette = Palette::of(ui);
    let mut action = None;
    show_section_heading(
        ui,
        "Backup and export",
        "A copy of the encrypted vault file, to keep somewhere other than this computer.",
    );
    let items = if item_count == 1 {
        "1 item".to_owned()
    } else {
        format!("{item_count} items")
    };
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
                            egui::RichText::new("Export encrypted backup")
                                .font(text_font(14.0, Weight::Semibold))
                                .color(palette.text_strong),
                        );
                        ui.label(small_text(
                            &format!("{items}, still encrypted. Only your password opens it."),
                            palette.text_weak,
                        ));
                    });
                },
                |ui| {
                    if ui
                        .add(primary_button(ui, "Export…").min_size(egui::vec2(0.0, 36.0)))
                        .clicked()
                    {
                        action = Some(SettingsAction::ExportBackup);
                    }
                },
            );
        });
    ui.add_space(14.0);
    ui.allocate_ui(egui::vec2(ui.available_width().min(560.0), 0.0), |ui| {
        show_warning_box(
            ui,
            Some("It keeps the password it has today."),
            "If you change the master password or recovery key later, this copy still opens \
             with the old ones.",
        );
    });
    show_progress_or_notice(ui, false, "", notice);
    action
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
                            egui::RichText::new("Lock when you step away")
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
            if settings.should_auto_lock {
                ui.add_space(12.0);
                if let Some(minutes) = show_auto_lock_time(ui, settings.auto_lock_minutes) {
                    action = Some(SettingsAction::SetAutoLockMinutes(minutes));
                }
            }
        });
    show_progress_or_notice(ui, false, "", notice);
    action
}

/// "After [5 minutes] without use", as a dropdown of the offered times. Returns a new choice.
fn show_auto_lock_time(ui: &mut egui::Ui, minutes: u32) -> Option<u32> {
    let palette = Palette::of(ui);
    let mut chosen = minutes;
    ui.horizontal(|ui| {
        let label = ui.label(small_text("After", palette.text_weak)).id;
        egui::ComboBox::from_id_salt("vault_auto_lock_minutes")
            .selected_text(minutes_text(minutes))
            .width(160.0)
            .show_ui(ui, |ui| {
                for choice in AUTO_LOCK_CHOICES {
                    ui.selectable_value(&mut chosen, choice, minutes_text(choice));
                }
            })
            .response
            .labelled_by(label);
        ui.label(small_text("without use", palette.text_weak));
    });
    (chosen != minutes).then_some(chosen)
}

pub(super) fn minutes_text(minutes: u32) -> String {
    match minutes {
        1 => "1 minute".to_owned(),
        60 => "1 hour".to_owned(),
        _ => format!("{minutes} minutes"),
    }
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
