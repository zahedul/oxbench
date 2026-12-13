//! The selected item: its fields in a grid, secrets masked until revealed, copy buttons, the
//! connection string for databases, and cards for password health and rotation.

use std::collections::HashSet;

use eframe::egui;

use super::browser::kind_glyph;
use super::clipboard::copy_secret;
use crate::backend::password::check_strength;
use crate::backend::vault::entries::{Entry, EntryKind, Field, VaultContents};
use crate::components::glyph_tile::{TileSize, TileTone, show_glyph_tile};
use crate::components::icon_button::{show_icon_button, show_small_button};
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

/// Long values and secrets take a full row; short ones sit two to a row.
const SHORT_VALUE_CHARS: usize = 28;
const ROTATION_DAYS: i64 = 90;
const SECONDS_PER_DAY: i64 = 86_400;
const MASK: &str = "••••••••••••••••";

pub enum DetailAction {
    Edit,
    /// The label of the field copied, such as "Password".
    Copied(String),
}

pub fn show_detail(
    ui: &mut egui::Ui,
    entry: &Entry,
    contents: &VaultContents,
    revealed: &mut HashSet<(String, usize)>,
) -> Option<DetailAction> {
    let mut action = None;
    let now = chrono::Utc::now().timestamp();
    egui::ScrollArea::vertical()
        .id_salt("vault_detail_scroll")
        .auto_shrink(false)
        .show(ui, |ui| {
            if show_heading(ui, entry, now) {
                action = Some(DetailAction::Edit);
            }
            ui.add_space(14.0);
            if let Some(copied) = show_fields(ui, entry, revealed) {
                action = Some(DetailAction::Copied(copied));
            }
            if let Some(copied) = show_connection_string(ui, entry) {
                action = Some(DetailAction::Copied(copied));
            }
            show_password_cards(ui, entry, contents, now);
            if !entry.notes.trim().is_empty() {
                ui.add_space(16.0);
                show_caps_label(ui, "Notes");
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&entry.notes).font(text_font(13.0, Weight::Regular)),
                    )
                    .wrap(),
                );
            }
        });
    action
}

/// The tile, the type and age, and Edit. Returns true when Edit is clicked.
fn show_heading(ui: &mut egui::Ui, entry: &Entry, now: i64) -> bool {
    let palette = Palette::of(ui);
    let mut is_edit = false;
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
                        "{} · updated {}",
                        entry.kind.singular(),
                        describe_age(now - entry.updated_at)
                    ))
                    .font(text_font(12.0, Weight::Regular))
                    .color(palette.text_weak),
                );
            });
        },
        |ui| {
            is_edit = show_small_button(ui, "Edit", "Edit this item", true).clicked();
        },
    );
    is_edit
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

/// `postgres://app_rw:••••@db-prod.internal:5432/innocube` for databases; copies the real one.
fn show_connection_string(ui: &mut egui::Ui, entry: &Entry) -> Option<String> {
    if entry.kind != EntryKind::Database {
        return None;
    }
    let host = entry.field("Host")?;
    let engine = entry.field("Engine").unwrap_or("postgres").to_lowercase();
    let user = entry.field("Username").unwrap_or_default();
    let password = entry.field("Password").unwrap_or_default();
    let port = entry
        .field("Port")
        .map_or_else(String::new, |port| format!(":{port}"));
    let database = entry
        .field("Database")
        .map_or_else(String::new, |name| format!("/{name}"));
    let credentials = |secret: &str| match (user.is_empty(), password.is_empty()) {
        (true, _) => String::new(),
        (false, true) => format!("{user}@"),
        (false, false) => format!("{user}:{secret}@"),
    };
    let shown = format!("{engine}://{}{host}{port}{database}", credentials("••••"));
    let real = format!("{engine}://{}{host}{port}{database}", credentials(password));
    show_caps_label(ui, "Connection string");
    ui.add_space(4.0);
    let mut is_copied = false;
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
                if show_icon_button(ui, icons::COPY, "Copy connection string").clicked() {
                    copy_secret(ui.ctx(), &real, true);
                    is_copied = true;
                }
            },
        );
    });
    ui.add_space(10.0);
    is_copied.then(|| "the connection string".to_owned())
}

/// Strength and rotation, for items that hold a password.
fn show_password_cards(ui: &mut egui::Ui, entry: &Entry, contents: &VaultContents, now: i64) {
    let Some(password) = entry.fields.iter().find(|field| {
        field.is_secret && field.label.eq_ignore_ascii_case("password") && !field.value.is_empty()
    }) else {
        return;
    };
    let strength = check_strength(&password.value);
    let reuse = contents.reuse_count(&entry.id, &password.value);
    let length = password.value.chars().count();
    let reuse_text = match reuse {
        0 => "never reused".to_owned(),
        1 => "also used by 1 other item".to_owned(),
        count => format!("also used by {count} other items"),
    };
    let is_healthy = strength.score >= 3 && reuse == 0;
    let health_title = format!("{} password", capitalize(strength.label));
    let days_left = ROTATION_DAYS - (now - entry.updated_at) / SECONDS_PER_DAY;
    let rotation_title = if days_left >= 0 {
        format!("Rotate in {days_left} days")
    } else {
        format!("Rotation overdue by {} days", -days_left)
    };
    ui.add_space(4.0);
    ui.columns(2, |columns| {
        show_fact_card(
            &mut columns[0],
            icons::CHECK_CIRCLE,
            is_healthy,
            &health_title,
            &format!("{length} characters · {reuse_text}"),
        );
        show_fact_card(
            &mut columns[1],
            icons::ARROWS_CLOCKWISE,
            days_left >= 0,
            &rotation_title,
            &format!("{ROTATION_DAYS}-day reminder"),
        );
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
pub fn describe_age(seconds: i64) -> String {
    match seconds.max(0) / SECONDS_PER_DAY {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        days => format!("{days} days ago"),
    }
}
