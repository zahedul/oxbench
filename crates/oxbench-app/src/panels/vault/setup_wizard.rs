//! First use, in three steps: choose the master password, save the recovery key, then the vault
//! opens. Nothing is written to disk until the user proves they saved the key.

use eframe::egui;

use crate::style::layout::STACK_COLUMNS_BELOW;

use crate::backend::password::{Strength, check_strength};
use crate::backend::save_file::{Readers, SaveOutcome, save_with_dialog};
use crate::backend::vault::recovery::RecoveryKey;
use crate::components::card::card_frame;
use crate::components::chip::show_bare_switch;
use crate::components::icon_button::{icon_label_button, primary_button};
use crate::components::input_row::show_secret_field;
use crate::components::status::{StatusTone, show_status};
use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

use super::clipboard::copy_secret;
use super::lock_screens::{MIN_PASSWORD_CHARS, password_problem};

const CARD_MAX_WIDTH: f32 = 1060.0;
const COLUMN_GAP: f32 = 32.0;
/// The left column's share of the card; the right holds the notes beside it.
const LEFT_SHARE: f32 = 0.62;
const HEADING_TILE_SIDE: f32 = 44.0;
const STEP_DOT_SIDE: f32 = 22.0;
const STRENGTH_SEGMENTS: u8 = 4;
const FOOTER: &str =
    "STORED ONLY ON THIS DEVICE · ENCRYPTED WITH AES-256-GCM · KEY DERIVED WITH ARGON2ID";

pub struct SetupForm {
    password: String,
    confirmation: String,
    is_revealed: bool,
    pub(super) should_auto_lock: bool,
    has_accepted_no_reset: bool,
}

impl Default for SetupForm {
    fn default() -> Self {
        Self {
            password: String::new(),
            confirmation: String::new(),
            is_revealed: false,
            should_auto_lock: true,
            has_accepted_no_reset: false,
        }
    }
}

#[derive(Default)]
pub struct RecoveryForm {
    last_group: String,
}

impl RecoveryForm {
    /// True once the user has typed back the last group of `key`.
    pub(super) fn is_confirmed(&self, key: &RecoveryKey) -> bool {
        self.last_group
            .trim()
            .eq_ignore_ascii_case(key.last_group())
    }
}

pub enum SetupAction {
    Continue(String),
    Cancel,
}

pub enum RecoveryAction {
    Back,
    Open,
    Saved(SaveOutcome),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Password,
    RecoveryKey,
}

/// Step 1: the master password, auto-lock, and the no-reset warning.
pub fn show_password_step(
    ui: &mut egui::Ui,
    form: &mut SetupForm,
    is_working: bool,
    notice: Option<&(StatusTone, String)>,
) -> Option<SetupAction> {
    let mut action = None;
    show_wizard_card(ui, Step::Password, |ui| {
        show_heading(
            ui,
            "Create your vault",
            "Choose a master password. It never leaves this device and is never stored.",
        );
        show_two_columns(
            ui,
            LEFT_SHARE,
            form,
            show_password_fields,
            show_password_notes,
        );
        ui.add_space(20.0);
        let can_continue = password_problem(&form.password, &form.confirmation).is_none()
            && form.has_accepted_no_reset
            && !is_working;
        let (is_cancelled, is_continued) = egui::Sides::new().show(
            ui,
            |ui| ui.add_enabled(!is_working, tall_button("Cancel")).clicked(),
            |ui| {
                let button =
                    primary_button(ui, "Continue to recovery key").min_size(egui::vec2(0.0, 40.0));
                ui.add_enabled(can_continue, button).clicked()
            },
        );
        if is_cancelled {
            action = Some(SetupAction::Cancel);
        }
        if is_continued {
            action = Some(SetupAction::Continue(form.password.clone()));
        }
        show_progress_or_notice(ui, is_working, "Creating the vault…", notice);
    });
    action
}

/// Step 2: the recovery key, shown once, with copy and save, and the last group typed back.
pub fn show_recovery_step(
    ui: &mut egui::Ui,
    key: &RecoveryKey,
    form: &mut RecoveryForm,
    notice: Option<&(StatusTone, String)>,
) -> Option<RecoveryAction> {
    let mut action = None;
    show_wizard_card(ui, Step::RecoveryKey, |ui| {
        show_heading(
            ui,
            "Save your recovery key",
            "Do this now. You will not be able to see it again.",
        );
        show_two_columns(
            ui,
            LEFT_SHARE,
            form,
            |ui, form| {
                if let Some(saved) = show_key_and_confirmation(ui, key, form) {
                    action = Some(RecoveryAction::Saved(saved));
                }
            },
            |ui, _| show_key_advice(ui),
        );
        ui.add_space(20.0);
        let is_confirmed = form.is_confirmed(key);
        let (is_back, is_opened) = egui::Sides::new().show(
            ui,
            |ui| ui.add(tall_button("Back")).clicked(),
            |ui| {
                let button = primary_button(ui, "Open my vault").min_size(egui::vec2(0.0, 40.0));
                ui.add_enabled(is_confirmed, button).clicked()
            },
        );
        if is_back {
            action = Some(RecoveryAction::Back);
        }
        if is_opened {
            action = Some(RecoveryAction::Open);
        }
        show_progress_or_notice(ui, false, "", notice);
    });
    action
}

fn show_password_fields(ui: &mut egui::Ui, form: &mut SetupForm) {
    let palette = Palette::of(ui);
    let label = show_label_row(ui, "Master password", |ui| {
        ui.label(small_text(
            &format!("At least {MIN_PASSWORD_CHARS} characters"),
            palette.text_weak,
        ));
    });
    show_secret_field(
        ui,
        "vault_new_password",
        &mut form.password,
        "Master password",
        &mut form.is_revealed,
    )
    .labelled_by(label);
    let strength = check_strength(&form.password);
    if !form.password.is_empty() {
        ui.add_space(8.0);
        show_strength_bar(ui, &strength);
    }
    ui.add_space(14.0);
    let is_matching = !form.confirmation.is_empty() && form.confirmation == form.password;
    let label = show_label_row(ui, "Confirm password", |ui| {
        if is_matching {
            ui.label(small_text("Matches", palette.success_text));
        } else if !form.confirmation.is_empty() {
            ui.label(small_text("Doesn't match yet", palette.error));
        }
    });
    show_secret_field(
        ui,
        "vault_confirm_password",
        &mut form.confirmation,
        "The same password",
        &mut form.is_revealed,
    )
    .labelled_by(label);
    ui.add_space(14.0);
    show_stronger_checklist(ui, &form.password, &strength);
}

/// A caption row above a field: the label on the left, a note on the right. Returns the
/// label's id, so the field can be named after it for screen readers.
pub(super) fn show_label_row(
    ui: &mut egui::Ui,
    text: &str,
    add_note: impl FnOnce(&mut egui::Ui),
) -> egui::Id {
    let palette = Palette::of(ui);
    let (label, ()) = egui::Sides::new().show(
        ui,
        |ui| {
            ui.label(
                egui::RichText::new(text)
                    .font(text_font(13.0, Weight::Semibold))
                    .color(palette.text_strong),
            )
            .id
        },
        add_note,
    );
    ui.add_space(4.0);
    label
}

pub(super) fn show_strength_bar(ui: &mut egui::Ui, strength: &Strength) {
    let color = strength_color(ui, strength);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
    paint_strength_segments(ui, rect, strength, color);
    ui.add_space(6.0);
    egui::Sides::new().show(
        ui,
        |ui| {
            ui.label(
                egui::RichText::new(strength.label)
                    .font(text_font(12.5, Weight::Semibold))
                    .color(color),
            );
        },
        |ui| {
            if strength.score <= 1 {
                ui.label(small_text("You can still continue", color));
            }
        },
    );
}

/// The bars and the verdict on one line, for forms where space is short.
pub(super) fn show_inline_strength(ui: &mut egui::Ui, strength: &Strength) {
    let color = strength_color(ui, strength);
    let verdict = ui.painter().layout_no_wrap(
        strength.label.to_owned(),
        text_font(11.5, Weight::Semibold),
        color,
    );
    let gap = 10.0;
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), verdict.size().y),
        egui::Sense::hover(),
    );
    let bars = egui::Rect::from_min_max(
        egui::pos2(row.left(), row.center().y - 2.0),
        egui::pos2(row.right() - verdict.size().x - gap, row.center().y + 2.0),
    );
    paint_strength_segments(ui, bars, strength, color);
    let verdict_left = row.right() - verdict.size().x;
    ui.painter()
        .galley(egui::pos2(verdict_left, row.top()), verdict, color);
}

fn strength_color(ui: &egui::Ui, strength: &Strength) -> egui::Color32 {
    let palette = Palette::of(ui);
    match strength.score {
        0 | 1 => palette.warning,
        2 => palette.accent.lerp_to_gamma(palette.warning, 0.5),
        _ => palette.success,
    }
}

fn paint_strength_segments(
    ui: &egui::Ui,
    rect: egui::Rect,
    strength: &Strength,
    color: egui::Color32,
) {
    let palette = Palette::of(ui);
    let filled = strength.score.clamp(1, STRENGTH_SEGMENTS);
    let gap = 6.0;
    let segment_width =
        (rect.width() - gap * f32::from(STRENGTH_SEGMENTS - 1)) / f32::from(STRENGTH_SEGMENTS);
    for segment in 0..STRENGTH_SEGMENTS {
        let left = rect.left() + f32::from(segment) * (segment_width + gap);
        let segment_rect = egui::Rect::from_min_size(
            egui::pos2(left, rect.top()),
            egui::vec2(segment_width, rect.height()),
        );
        let fill = if segment < filled {
            color
        } else {
            palette.track
        };
        ui.painter().rect_filled(segment_rect, 2.0, fill);
    }
}

pub(super) fn show_stronger_checklist(ui: &mut egui::Ui, password: &str, strength: &Strength) {
    let palette = Palette::of(ui);
    let length = password.chars().count();
    let checks = [
        (
            length >= MIN_PASSWORD_CHARS,
            format!("{MIN_PASSWORD_CHARS} or more characters"),
        ),
        (
            !password.is_empty() && !strength.is_common_password,
            "Not a common or leaked password".to_owned(),
        ),
    ];
    egui::Frame::new()
        .fill(palette.tile.gamma_multiply(0.6))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_caps_label(ui, "Make it stronger (optional)");
            for (is_met, text) in checks {
                ui.horizontal(|ui| {
                    show_check_dot(ui, is_met);
                    ui.label(
                        egui::RichText::new(text)
                            .font(text_font(13.0, Weight::Regular))
                            .color(palette.text),
                    );
                });
            }
        });
}

fn show_check_dot(ui: &mut egui::Ui, is_met: bool) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
    if is_met {
        ui.painter()
            .circle_filled(rect.center(), 9.0, palette.accent);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icons::CHECK,
            icon_font(11.0),
            palette.on_accent,
        );
    } else {
        ui.painter()
            .circle_filled(rect.center(), 9.0, palette.track);
    }
}

fn show_password_notes(ui: &mut egui::Ui, form: &mut SetupForm) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    show_icon_tile(ui, icons::CLOCK, 32.0);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("Auto-lock after 5 minutes")
                                .font(text_font(13.5, Weight::Semibold))
                                .color(palette.text_strong),
                        );
                        ui.add(
                            egui::Label::new(small_text(
                                "Also locks when the window loses focus",
                                palette.text_weak,
                            ))
                            .wrap(),
                        );
                    });
                },
                |ui| {
                    show_bare_switch(ui, &mut form.should_auto_lock, "Auto-lock");
                },
            );
        });
    ui.add_space(12.0);
    show_warning_box(
        ui,
        Some("There is no reset."),
        "If you forget this password, only your recovery key can open the vault.",
    );
    ui.add_space(12.0);
    ui.checkbox(
        &mut form.has_accepted_no_reset,
        "I understand I need my recovery key if I lose access",
    );
}

/// Returns what happened when the key was saved to a file.
pub(super) fn show_key_and_confirmation(
    ui: &mut egui::Ui,
    key: &RecoveryKey,
    form: &mut RecoveryForm,
) -> Option<SaveOutcome> {
    let palette = Palette::of(ui);
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "This 24-character key is the only way back in if you forget your password. It \
                 is shown once.",
            )
            .font(text_font(13.5, Weight::Regular))
            .color(palette.text),
        )
        .wrap(),
    );
    ui.add_space(12.0);
    show_key_groups(ui, key);
    ui.add_space(12.0);
    let mut saved = None;
    ui.horizontal(|ui| {
        if ui.add(icon_label_button(icons::COPY, "Copy")).clicked() {
            copy_secret(ui.ctx(), &key.grouped(), true);
        }
        if ui
            .add(icon_label_button(icons::DOWNLOAD_SIMPLE, "Save as file"))
            .clicked()
        {
            let contents = format!(
                "Oxbench vault recovery key\n\n{}\n\nKeep this somewhere safe, away from this computer.\n",
                key.grouped().as_str()
            );
            saved = save_with_dialog(
                "Save the recovery key",
                "oxbench-recovery-key.txt",
                None,
                contents.as_bytes(),
                Readers::OwnerOnly,
            );
        }
    });
    ui.add_space(16.0);
    let label = ui.label(
        egui::RichText::new("Confirm the last 4 characters")
            .font(text_font(13.0, Weight::Semibold))
            .color(palette.text_strong),
    );
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut form.last_group)
            .align(egui::Align2::LEFT_CENTER)
            .id_salt("vault_recovery_confirm")
            .font(mono_font(15.0, Weight::Medium))
            .char_limit(4)
            .desired_width(f32::INFINITY),
    )
    .labelled_by(label.id);
    ui.add_space(4.0);
    ui.label(small_text(
        "Type the last 4 characters to prove you saved it.",
        palette.text_weak,
    ));
    saved
}

fn show_key_groups(ui: &mut egui::Ui, key: &RecoveryKey) {
    let palette = Palette::of(ui);
    let columns = 3;
    let gap = 12.0;
    let box_width = (ui.available_width() - gap * 2.0) / 3.0;
    let groups: Vec<&str> = key.groups().collect();
    for row in groups.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for group in row {
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(box_width, 56.0), egui::Sense::hover());
                ui.painter().rect(
                    rect,
                    10,
                    palette.surface,
                    egui::Stroke::new(1.0, palette.border),
                    egui::StrokeKind::Inside,
                );
                let spaced: String = group
                    .chars()
                    .flat_map(|c| [c, '\u{2009}'])
                    .collect::<String>()
                    .trim_end()
                    .to_owned();
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    spaced,
                    mono_font(18.0, Weight::Semibold),
                    palette.text_strong,
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, *group)
                });
            }
        });
        ui.add_space(gap);
    }
}

pub(super) fn show_key_advice(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    ui.spacing_mut().item_spacing.y = 10.0;
    show_caps_label(ui, "Where to keep it");
    ui.add_space(8.0);
    for place in [
        "In your password manager, as a secure note",
        "Printed, in a drawer or a safe",
        "Somewhere that is not this computer",
    ] {
        show_advice_row(ui, icons::CHECK, palette.accent_text, place);
    }
    ui.add_space(14.0);
    show_caps_label(ui, "Do not");
    ui.add_space(8.0);
    for mistake in [
        "Email it or paste it into a chat",
        "Keep it only inside this vault",
        "Screenshot it to your photo library",
    ] {
        show_advice_row(ui, icons::X, palette.warning, mistake);
    }
    ui.add_space(14.0);
    show_warning_box(
        ui,
        None,
        "Saving as a file writes the key in plain text. Move it somewhere safe, then delete the \
         copy.",
    );
}

fn show_advice_row(ui: &mut egui::Ui, icon: &str, icon_color: egui::Color32, text: &str) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.label(icons::icon_text(icon).size(14.0).color(icon_color));
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(text_font(13.5, Weight::Regular))
                    .color(palette.text),
            )
            .wrap(),
        );
    });
}

pub(super) fn show_warning_box(ui: &mut egui::Ui, lead: Option<&str>, text: &str) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.warning.gamma_multiply(0.12))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                if lead.is_some() {
                    ui.label(
                        icons::icon_text(icons::WARNING)
                            .size(15.0)
                            .color(palette.warning),
                    );
                }
                let mut job = egui::text::LayoutJob::default();
                let color = palette.warning.lerp_to_gamma(palette.text_strong, 0.35);
                if let Some(lead) = lead {
                    job.append(
                        &format!("{lead} "),
                        0.0,
                        egui::TextFormat::simple(text_font(13.0, Weight::Bold), color),
                    );
                }
                job.append(
                    text,
                    0.0,
                    egui::TextFormat::simple(text_font(13.0, Weight::Regular), color),
                );
                ui.add(egui::Label::new(job).wrap());
            });
        });
}

/// The centred card with the step indicator, and the security line under it.
fn show_wizard_card(ui: &mut egui::Ui, step: Step, add_contents: impl FnOnce(&mut egui::Ui)) {
    let palette = Palette::of(ui);
    egui::ScrollArea::vertical()
        .id_salt("vault_setup_wizard")
        .auto_shrink(false)
        .show(ui, |ui| {
            let width = CARD_MAX_WIDTH.min(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.set_max_width(width);
                card_frame(&palette).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        show_steps(ui, step);
                        ui.add_space(18.0);
                        add_contents(ui);
                    });
                });
                ui.add_space(18.0);
                ui.label(
                    egui::RichText::new(FOOTER)
                        .font(mono_font(11.0, Weight::Medium))
                        .color(palette.text_weak),
                );
            });
        });
}

fn show_steps(ui: &mut egui::Ui, current: Step) {
    let palette = Palette::of(ui);
    let steps = [
        (Step::Password, "Password"),
        (Step::RecoveryKey, "Recovery key"),
    ];
    let current_index = steps
        .iter()
        .position(|(step, _)| *step == current)
        .unwrap_or(0);
    ui.horizontal(|ui| {
        let labels = steps.iter().map(|(_, label)| *label).chain(["Done"]);
        for (index, label) in labels.enumerate() {
            if index > 0 {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(28.0, STEP_DOT_SIDE), egui::Sense::hover());
                ui.painter().hline(
                    rect.x_range(),
                    rect.center().y,
                    egui::Stroke::new(1.0, palette.border_strong),
                );
            }
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(STEP_DOT_SIDE, STEP_DOT_SIDE),
                egui::Sense::hover(),
            );
            let center = rect.center();
            let radius = STEP_DOT_SIDE / 2.0;
            let is_done = index < current_index;
            let is_current = index == current_index;
            if is_done || is_current {
                ui.painter().circle_filled(center, radius, palette.accent);
            } else {
                ui.painter().circle_filled(center, radius, palette.tile);
            }
            let (mark, font, color) = if is_done {
                (icons::CHECK.to_owned(), icon_font(12.0), palette.on_accent)
            } else {
                let color = if is_current {
                    palette.on_accent
                } else {
                    palette.tile_text
                };
                (
                    (index + 1).to_string(),
                    text_font(11.5, Weight::Semibold),
                    color,
                )
            };
            ui.painter()
                .text(center, egui::Align2::CENTER_CENTER, mark, font, color);
            let weight = if is_current {
                Weight::Semibold
            } else {
                Weight::Regular
            };
            let color = if is_current {
                palette.text_strong
            } else {
                palette.text_weak
            };
            ui.label(
                egui::RichText::new(label)
                    .font(text_font(13.0, weight))
                    .color(color),
            );
        }
    });
}

fn show_heading(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        show_icon_tile(ui, icons::VAULT, HEADING_TILE_SIDE);
        ui.add_space(4.0);
        ui.vertical(|ui| {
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
        });
    });
    ui.add_space(18.0);
}

fn show_icon_tile(ui: &mut egui::Ui, icon: &str, side: f32) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, side * 0.25, palette.accent_soft);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        icon_font(side * 0.5),
        palette.accent_text,
    );
}

/// Two columns side by side, each given `state` in turn; stacked when the page is narrow.
pub(super) fn show_two_columns<T: ?Sized>(
    ui: &mut egui::Ui,
    left_share: f32,
    state: &mut T,
    add_left: impl FnOnce(&mut egui::Ui, &mut T),
    add_right: impl FnOnce(&mut egui::Ui, &mut T),
) {
    let width = ui.available_width();
    if width < STACK_COLUMNS_BELOW {
        add_left(ui, state);
        ui.add_space(COLUMN_GAP);
        add_right(ui, state);
        return;
    }
    let left_width = ((width - COLUMN_GAP) * left_share).floor();
    let right_width = width - COLUMN_GAP - left_width;
    let spacing = ui.spacing().item_spacing;
    ui.horizontal_top(|ui| {
        // No gap from the row itself; the columns get back the normal spacing inside.
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(left_width);
            add_left(ui, state);
        });
        ui.add_space(COLUMN_GAP);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(right_width);
            add_right(ui, state);
        });
    });
}

fn show_caps_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(mono_font(11.0, Weight::Semibold))
            .color(Palette::of(ui).text_weak),
    );
}

pub(super) fn small_text(text: &str, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text)
        .font(text_font(12.5, Weight::Regular))
        .color(color)
}

pub(super) fn tall_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(label).min_size(egui::vec2(0.0, 40.0))
}

pub(super) fn show_progress_or_notice(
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
