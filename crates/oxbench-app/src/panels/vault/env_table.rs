//! An env file's variables as a key/value table. The table reads and writes the same
//! `KEY=value` text the item has always stored, so older items open unchanged, and lines that
//! aren't variables (comments, blank lines) are kept where they were.

use std::collections::HashSet;

use eframe::egui;

use super::clipboard::copy_secret;
use crate::components::icon_button::{ICON_BUTTON_SIZE, icon_label_button, show_icon_button};
use crate::style::fonts::{Weight, mono_font};
use crate::style::icons;
use crate::style::palette::Palette;

/// The formats an env file can be copied out in.
pub const ENV_FORMATS: &[&str] = &[".env (KEY=value)", "Shell (export KEY=value)"];
const KEY_SHARE: f32 = 0.4;
const ROW_HEIGHT: f32 = 32.0;
/// Rows shown before the table scrolls, so a long file doesn't push the rest of the form away.
const VISIBLE_ROWS: f32 = 6.0;
const CELL_FONT_SIZE: f32 = 12.5;

#[derive(Clone, PartialEq, Eq, Debug)]
enum Line {
    Variable { key: String, value: String },
    Other(String),
}

fn parse_lines(text: &str) -> Vec<Line> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n')
        .map(|line| match line.split_once('=') {
            Some((key, value)) if !line.trim_start().starts_with('#') => Line::Variable {
                key: key.to_owned(),
                value: value.to_owned(),
            },
            _ => Line::Other(line.to_owned()),
        })
        .collect()
}

fn join_lines(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| match line {
            Line::Variable { key, value } => format!("{key}={value}"),
            Line::Other(text) => text.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn count_variables(text: &str) -> usize {
    parse_lines(text)
        .iter()
        .filter(|line| matches!(line, Line::Variable { .. }))
        .count()
}

/// `imported` laid over `text`: a key already there takes the imported value, a new one goes
/// at the end.
fn merge(text: &str, imported: &str) -> String {
    let mut lines = parse_lines(text);
    for line in parse_lines(imported) {
        let Line::Variable { key, value } = line else {
            continue;
        };
        let existing = lines.iter_mut().find_map(|line| match line {
            Line::Variable {
                key: existing_key,
                value: existing_value,
            } if *existing_key == key => Some(existing_value),
            _ => None,
        });
        match existing {
            Some(existing_value) => *existing_value = value,
            None => lines.push(Line::Variable { key, value }),
        }
    }
    join_lines(&lines)
}

/// The variables in `format`, one per line, ready to paste into a file or a shell.
fn export(text: &str, format: &str) -> String {
    let is_shell = format == ENV_FORMATS[1];
    parse_lines(text)
        .iter()
        .filter_map(|line| match line {
            Line::Variable { key, value } if is_shell => Some(format!("export {key}={value}")),
            Line::Variable { key, value } => Some(format!("{key}={value}")),
            Line::Other(_) => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns what was copied, when "Copy as" is clicked.
pub fn show_env_table(
    ui: &mut egui::Ui,
    text: &mut String,
    format: &str,
    revealed: &mut HashSet<usize>,
) -> Option<String> {
    let mut lines = parse_lines(text);
    let is_changed = show_rows(ui, &mut lines, revealed);
    if is_changed {
        *text = join_lines(&lines);
    }
    ui.add_space(8.0);
    show_table_buttons(ui, text, format)
}

/// The header and one editable row per variable. Returns true if anything changed.
fn show_rows(ui: &mut egui::Ui, lines: &mut Vec<Line>, revealed: &mut HashSet<usize>) -> bool {
    let palette = Palette::of(ui);
    let mut is_changed = false;
    let mut removed = None;
    egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke(ui.visuals().widgets.inactive.bg_stroke)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            show_header(ui);
            let mut ordinal = 0;
            egui::ScrollArea::vertical()
                .id_salt("vault_env_rows")
                .max_height(VISIBLE_ROWS * (ROW_HEIGHT + 1.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (index, line) in lines.iter_mut().enumerate() {
                        let Line::Variable { key, value } = line else {
                            continue;
                        };
                        let (line_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(line_rect, 0.0, palette.border);
                        let row = show_row(ui, ordinal, key, value, revealed.contains(&ordinal));
                        is_changed |= row.is_changed;
                        if row.is_toggled && !revealed.remove(&ordinal) {
                            revealed.insert(ordinal);
                        }
                        if row.is_removed {
                            removed = Some(index);
                        }
                        ordinal += 1;
                    }
                });
            if ordinal == 0 {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    ui.weak("No variables yet. Add one, or import a .env file.");
                });
                ui.add_space(10.0);
            }
        });
    if let Some(index) = removed {
        lines.remove(index);
        revealed.clear();
        is_changed = true;
    }
    is_changed
}

fn show_header(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::hover());
    let corner = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius {
            sw: 0,
            se: 0,
            ..corner
        },
        palette.tile,
    );
    let font = mono_font(10.5, Weight::Semibold);
    let value_left = rect.left() + rect.width() * KEY_SHARE;
    for (left, text) in [(rect.left() + 14.0, "KEY"), (value_left + 14.0, "VALUE")] {
        ui.painter().text(
            egui::pos2(left, rect.center().y),
            egui::Align2::LEFT_CENTER,
            text,
            font.clone(),
            palette.text_weak,
        );
    }
}

struct RowOutcome {
    is_changed: bool,
    is_toggled: bool,
    is_removed: bool,
}

fn show_row(
    ui: &mut egui::Ui,
    ordinal: usize,
    key: &mut String,
    value: &mut String,
    is_revealed: bool,
) -> RowOutcome {
    let mut outcome = RowOutcome {
        is_changed: false,
        is_toggled: false,
        is_removed: false,
    };
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let is_hovered = ui.rect_contains_pointer(ui.max_rect());
            ui.spacing_mut().item_spacing.x = 0.0;
            // Table rows are denser than form fields; the global input height would double them.
            ui.spacing_mut().interact_size.y = ROW_HEIGHT;
            let cell = || egui::Frame::NONE.inner_margin(egui::Margin::symmetric(14, 0));
            let key_edit = egui::TextEdit::singleline(key)
                .id_salt(("vault_env_key", ordinal))
                .frame(cell())
                .font(mono_font(CELL_FONT_SIZE, Weight::Regular))
                .hint_text("KEY")
                .min_size(egui::vec2(0.0, ROW_HEIGHT))
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(width * KEY_SHARE);
            let key_response = ui.add(key_edit);
            name_for_screen_readers(ui, &key_response, "Variable name");
            outcome.is_changed |= key_response.changed();
            let buttons_width = 64.0;
            let value_edit = egui::TextEdit::singleline(value)
                .id_salt(("vault_env_value", ordinal))
                .frame(cell())
                .font(mono_font(CELL_FONT_SIZE, Weight::Regular))
                .password(!is_revealed)
                .hint_text("value")
                .min_size(egui::vec2(0.0, ROW_HEIGHT))
                .align(egui::Align2::LEFT_CENTER)
                .desired_width((ui.available_width() - buttons_width).max(40.0));
            let value_response = ui.add(value_edit);
            name_for_screen_readers(ui, &value_response, "Variable value");
            outcome.is_changed |= value_response.changed();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                let name = if key.is_empty() {
                    "this variable"
                } else {
                    key.as_str()
                };
                // Only the eye shows at rest, as in the design; delete appears on the row in use.
                if is_hovered {
                    outcome.is_removed =
                        show_icon_button(ui, icons::TRASH, &format!("Remove {name}")).clicked();
                } else {
                    ui.add_space(ICON_BUTTON_SIZE);
                }
                let (icon, caption) = if is_revealed {
                    (icons::EYE_SLASH, format!("Hide {name}"))
                } else {
                    (icons::EYE, format!("Show {name}"))
                };
                outcome.is_toggled = show_icon_button(ui, icon, &caption).clicked();
            });
        },
    );
    outcome
}

/// A table cell has no caption of its own to be named after, and hint text is only a
/// placeholder, so the name is set directly.
fn name_for_screen_readers(ui: &egui::Ui, response: &egui::Response, name: &str) {
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
}

/// Import .env, Add variable and Copy as. Returns what was copied.
fn show_table_buttons(ui: &mut egui::Ui, text: &mut String, format: &str) -> Option<String> {
    let palette = Palette::of(ui);
    let error_id = egui::Id::unique("vault_env_import_error");
    let mut copied = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if ui
            .add(icon_label_button(icons::DOWNLOAD_SIMPLE, "Import .env"))
            .clicked()
        {
            let error = import_env_file(text).err();
            ui.data_mut(|data| {
                if let Some(message) = error {
                    data.insert_temp(error_id, message);
                } else {
                    data.remove::<String>(error_id);
                }
            });
        }
        if ui
            .add(icon_label_button(icons::PLUS, "Add variable"))
            .clicked()
        {
            let mut lines = parse_lines(text);
            lines.push(Line::Variable {
                key: String::new(),
                value: String::new(),
            });
            *text = join_lines(&lines);
        }
        let is_shell = format == ENV_FORMATS[1];
        let caption = if is_shell {
            "Copy as shell"
        } else {
            "Copy as .env"
        };
        if ui.add(icon_label_button(icons::COPY, caption)).clicked() {
            copy_secret(ui.ctx(), &export(text, format), true);
            copied = Some("the variables".to_owned());
        }
    });
    if let Some(message) = ui.data(|data| data.get_temp::<String>(error_id)) {
        ui.add_space(4.0);
        ui.colored_label(palette.error, message);
    }
    copied
}

/// Asks for a .env file and lays its variables over `text`. Cancelling the dialog is not an
/// error.
fn import_env_file(text: &mut String) -> Result<(), String> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Import a .env file")
        .pick_file()
    else {
        return Ok(());
    };
    let imported = std::fs::read_to_string(&path)
        .map_err(|error| format!("Couldn't read {}: {error}", path.display()))?;
    *text = merge(text, &imported);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# staging\nDATABASE_URL=postgres://db\n\nTOKEN=a=b";

    #[test]
    fn parsing_and_joining_gives_back_the_same_text() {
        assert_eq!(join_lines(&parse_lines(SAMPLE)), SAMPLE);
        assert_eq!(count_variables(SAMPLE), 2);
    }

    #[test]
    fn importing_updates_known_keys_and_adds_new_ones() {
        let merged = merge(SAMPLE, "TOKEN=new\nREDIS_URL=redis://cache\n# ignored");
        assert_eq!(
            merged,
            "# staging\nDATABASE_URL=postgres://db\n\nTOKEN=new\nREDIS_URL=redis://cache"
        );
    }

    #[test]
    fn exporting_drops_comments_and_can_add_export() {
        assert_eq!(
            export(SAMPLE, ENV_FORMATS[0]),
            "DATABASE_URL=postgres://db\nTOKEN=a=b"
        );
        assert_eq!(
            export(SAMPLE, ENV_FORMATS[1]),
            "export DATABASE_URL=postgres://db\nexport TOKEN=a=b"
        );
    }
}
