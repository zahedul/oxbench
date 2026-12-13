//! The selected item: its fields in a grid, secrets masked until revealed, copy buttons, the
//! connection string for databases, and cards for password health and rotation.

use std::collections::HashSet;

use eframe::egui;

use super::browser::kind_glyph;
use super::clipboard::copy_secret;
use crate::backend::markdown::document::parse_document;
use crate::backend::password::check_strength;
use crate::backend::vault::entries::{Entry, Field, VaultContents};
use crate::components::glyph_tile::{TileSize, TileTone, show_glyph_tile};
use crate::components::icon_button::{
    show_icon_button, show_small_button, show_toggle_icon_button,
};
use crate::panels::markdown::{PreviewState, show_inline_markdown};
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

/// Long values and secrets take a full row; short ones sit two to a row.
const SHORT_VALUE_CHARS: usize = 28;
const SECONDS_PER_DAY: i64 = 86_400;
/// How long after a save the item reads "saved just now".
const JUST_NOW_SECONDS: i64 = 120;
const MASK: &str = "••••••••••••••••";

pub enum DetailAction {
    Edit,
    ToggleFavorite,
    /// The label of the field copied, such as "Password".
    Copied(String),
}

pub fn show_detail(
    ui: &mut egui::Ui,
    entry: &Entry,
    contents: &VaultContents,
    revealed: &mut HashSet<(String, usize)>,
    notes_view: &mut PreviewState,
) -> Option<DetailAction> {
    let mut action = None;
    let now = chrono::Utc::now().timestamp();
    egui::ScrollArea::vertical()
        .id_salt("vault_detail_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            if let Some(heading_action) = show_heading(ui, entry, now) {
                action = Some(heading_action);
            }
            ui.add_space(14.0);
            if let Some(copied) = show_fields(ui, entry, revealed) {
                action = Some(DetailAction::Copied(copied));
            }
            if let Some(copied) = show_connection_string(ui, entry) {
                action = Some(DetailAction::Copied(copied));
            }
            if let Some(copied) = show_ssh_command(ui, entry) {
                action = Some(DetailAction::Copied(copied));
            }
            show_fact_cards(ui, entry, contents, now);
            show_tags(ui, entry);
            if !entry.notes.trim().is_empty() {
                ui.add_space(16.0);
                show_caps_label(ui, "Notes");
                ui.add_space(6.0);
                let blocks = parse_document(&entry.notes);
                if let Some(link) = show_inline_markdown(ui, &blocks, notes_view) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(link));
                }
            }
        });
    action
}

/// The tile, the type and age, the favorite star and Edit.
fn show_heading(ui: &mut egui::Ui, entry: &Entry, now: i64) -> Option<DetailAction> {
    let palette = Palette::of(ui);
    let mut action = None;
    egui::Sides::new().shrink_left().truncate().show(
        ui,
        |ui| {
            show_glyph_tile(
                ui,
                kind_glyph(entry.kind),
                TileSize::Medium,
                TileTone::Tinted,
            );
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(&entry.name)
                        .font(text_font(15.0, Weight::Bold))
                        .color(palette.text_strong),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {}",
                        entry.kind.singular(),
                        describe_saved(now - entry.updated_at)
                    ))
                    .font(text_font(12.0, Weight::Regular))
                    .color(palette.text_weak),
                );
            });
        },
        |ui| {
            if show_small_button(ui, "Edit", "Edit this item", true).clicked() {
                action = Some(DetailAction::Edit);
            }
            let label = if entry.is_favorite {
                "Remove item from favorites"
            } else {
                "Add item to favorites"
            };
            if show_toggle_icon_button(ui, icons::STAR, label, entry.is_favorite).clicked() {
                action = Some(DetailAction::ToggleFavorite);
            }
        },
    );
    action
}

/// Returns the label of a field whose value was copied.
fn show_fields(
    ui: &mut egui::Ui,
    entry: &Entry,
    revealed: &mut HashSet<(String, usize)>,
) -> Option<String> {
    let mut copied = None;
    let filled: Vec<(usize, &Field)> = entry
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| !field.value.is_empty())
        .collect();
    let mut index = 0;
    while index < filled.len() {
        let (at, field) = filled[index];
        let next = filled.get(index + 1).copied();
        let pair = next.filter(|(_, other)| is_short(field) && is_short(other));
        if let Some((next_at, next_field)) = pair {
            ui.columns(2, |columns| {
                if let Some(label) = show_field(&mut columns[0], entry, at, field, revealed) {
                    copied = Some(label);
                }
                if let Some(label) =
                    show_field(&mut columns[1], entry, next_at, next_field, revealed)
                {
                    copied = Some(label);
                }
            });
            index += 2;
        } else {
            if let Some(label) = show_field(ui, entry, at, field, revealed) {
                copied = Some(label);
            }
            index += 1;
        }
        ui.add_space(10.0);
    }
    if filled.is_empty() {
        ui.weak("No fields filled in yet. Use Edit to add them.");
    }
    copied
}

fn is_short(field: &Field) -> bool {
    !field.is_secret
        && field.value.chars().count() <= SHORT_VALUE_CHARS
        && !field.value.contains('\n')
}

/// One field: a caps label over its value, with reveal and copy. Returns the label if copied.
fn show_field(
    ui: &mut egui::Ui,
    entry: &Entry,
    index: usize,
    field: &Field,
    revealed: &mut HashSet<(String, usize)>,
) -> Option<String> {
    let key = (entry.id.clone(), index);
    let is_revealed = !field.is_secret || revealed.contains(&key);
    let shown = if is_revealed {
        field.value.as_str()
    } else {
        MASK
    };
    show_caps_label(ui, &field.label);
    ui.add_space(4.0);
    let is_multiline = is_revealed && field.value.contains('\n');
    let mut is_copied = false;
    show_value_box(ui, |ui| {
        egui::Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                let first_line = if is_multiline {
                    format!("{} lines", field.value.lines().count())
                } else {
                    shown.to_owned()
                };
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(first_line).font(mono_font(12.5, Weight::Regular)),
                    )
                    .truncate(),
                );
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if show_icon_button(ui, icons::COPY, &format!("Copy {}", field.label)).clicked() {
                    copy_secret(ui.ctx(), &field.value, field.is_secret);
                    is_copied = true;
                }
                if field.is_secret {
                    let (icon, label) = if is_revealed {
                        (icons::EYE_SLASH, format!("Hide {}", field.label))
                    } else {
                        (icons::EYE, format!("Show {}", field.label))
                    };
                    if show_icon_button(ui, icon, &label).clicked() {
                        if is_revealed {
                            revealed.remove(&key);
                        } else {
                            revealed.insert(key.clone());
                        }
                    }
                }
            },
        );
        if is_multiline {
            ui.add(
                egui::Label::new(egui::RichText::new(shown).font(mono_font(12.5, Weight::Regular)))
                    .wrap(),
            );
        }
    });
    is_copied.then(|| field.label.clone())
}

fn show_value_box(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

/// `postgres://app_rw:••••@db-prod.internal:5432/orders` for databases; copies the real one.
fn show_connection_string(ui: &mut egui::Ui, entry: &Entry) -> Option<String> {
    let shown = entry.connection_string(true)?;
    if !show_command_box(ui, "Connection string", shown, "Copy connection string") {
        return None;
    }
    let real = entry.connection_string(false)?;
    copy_secret(ui.ctx(), &real, true);
    Some("the connection string".to_owned())
}

/// `ssh deploy@bastion.example.com -p 2222` for SSH keys, ready to paste into a terminal.
fn show_ssh_command(ui: &mut egui::Ui, entry: &Entry) -> Option<String> {
    let command = entry.ssh_command()?;
    if !show_command_box(ui, "SSH command", command.clone(), "Copy SSH command") {
        return None;
    }
    copy_secret(ui.ctx(), &command, false);
    Some("the SSH command".to_owned())
}

/// A caption over one line of monospace text with a Copy button. Returns true when clicked.
fn show_command_box(ui: &mut egui::Ui, caption: &str, shown: String, copy_label: &str) -> bool {
    show_caps_label(ui, caption);
    ui.add_space(4.0);
    let mut is_clicked = false;
    show_value_box(ui, |ui| {
        egui::Sides::new().shrink_left().truncate().show(
            ui,
            |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(shown).font(mono_font(12.5, Weight::Regular)),
                    )
                    .truncate(),
                );
            },
            |ui| {
                is_clicked = show_icon_button(ui, icons::COPY, copy_label).clicked();
            },
        );
    });
    ui.add_space(10.0);
    is_clicked
}

/// Password strength, for items with a password, and the rotation reminder when one is set.
fn show_fact_cards(ui: &mut egui::Ui, entry: &Entry, contents: &VaultContents, now: i64) {
    let mut cards: Vec<(&str, bool, String, String)> = Vec::new();
    if let Some(password) = entry.fields.iter().find(|field| {
        field.is_secret && field.label.eq_ignore_ascii_case("password") && !field.value.is_empty()
    }) {
        let strength = check_strength(&password.value);
        let reuse = contents.reuse_count(&entry.id, &password.value);
        let reuse_text = match reuse {
            0 => "never reused".to_owned(),
            1 => "also used by 1 other item".to_owned(),
            count => format!("also used by {count} other items"),
        };
        cards.push((
            icons::CHECK_CIRCLE,
            strength.score >= 3 && reuse == 0,
            format!("{} password", capitalize(strength.label)),
            format!(
                "{} characters · {reuse_text}",
                password.value.chars().count()
            ),
        ));
    }
    if let Some(rotation_days) = entry.rotation_days {
        let days_left = i64::from(rotation_days) - (now - entry.updated_at) / SECONDS_PER_DAY;
        let title = if days_left >= 0 {
            format!("Rotate in {days_left} days")
        } else {
            format!("Rotation overdue by {} days", -days_left)
        };
        let detail = if now - entry.updated_at < JUST_NOW_SECONDS {
            "Reminder set".to_owned()
        } else {
            format!("{rotation_days}-day reminder")
        };
        cards.push((icons::CLOCK, days_left >= 0, title, detail));
    }
    if cards.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.columns(cards.len(), |columns| {
        for (column, (icon, is_good, title, detail)) in columns.iter_mut().zip(&cards) {
            show_fact_card(column, icon, *is_good, title, detail);
        }
    });
}

fn show_tags(ui: &mut egui::Ui, entry: &Entry) {
    if entry.tags.is_empty() {
        return;
    }
    let palette = Palette::of(ui);
    ui.add_space(16.0);
    show_caps_label(ui, "Tags");
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for tag in &entry.tags {
            egui::Frame::new()
                .fill(palette.accent_soft)
                .corner_radius(20)
                .inner_margin(egui::Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tag)
                            .font(text_font(12.5, Weight::Semibold))
                            .color(palette.accent_text),
                    );
                });
        }
    });
}

fn show_fact_card(ui: &mut egui::Ui, icon: &str, is_good: bool, title: &str, detail: &str) {
    let palette = Palette::of(ui);
    let icon_color = if is_good {
        palette.success
    } else {
        palette.warning
    };
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    crate::style::icons::icon_text(icon)
                        .size(17.0)
                        .color(icon_color),
                );
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(title)
                            .font(text_font(13.0, Weight::Semibold))
                            .color(palette.text_strong),
                    );
                    ui.label(
                        egui::RichText::new(detail)
                            .font(text_font(12.0, Weight::Regular))
                            .color(palette.text_weak),
                    );
                });
            });
        });
}

fn show_caps_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(mono_font(11.0, Weight::Medium))
            .color(Palette::of(ui).text_weak),
    );
}

fn capitalize(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

/// "today", "yesterday", "18 days ago".
/// "saved just now" right after a save, "updated 3 days ago" later.
fn describe_saved(seconds: i64) -> String {
    if seconds < JUST_NOW_SECONDS {
        return "saved just now".to_owned();
    }
    format!("updated {}", describe_age(seconds))
}

pub fn describe_age(seconds: i64) -> String {
    match seconds.max(0) / SECONDS_PER_DAY {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        days => format!("{days} days ago"),
    }
}
