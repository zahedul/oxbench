//! The item form's custom fields: anything that doesn't fit the type's own fields. Each is one
//! row with a drag handle, its name, its type, its value and a remove button. "Add field"
//! picks the type from a menu; the new row waits for Enter to keep it or Esc to drop it.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::backend::vault::entries::{Field, FieldKind};
use crate::components::icon_button::{ICON_BUTTON_SIZE, show_icon_button};
use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const LABEL_WIDTH: f32 = 150.0;
/// How long a revealed secret stays readable before it hides itself again.
const REVEAL_DURATION: Duration = Duration::from_secs(10);
const MENU_OPTION_SIZE: egui::Vec2 = egui::vec2(218.0, 48.0);

/// What the rows remember between frames.
#[derive(Default)]
pub struct CustomFields {
    /// The row just added, until Enter keeps it or Esc drops it.
    new_field: Option<usize>,
    /// Fields opened from their chip for editing, by field index. Every other field shows as
    /// a chip by the header.
    open: HashSet<usize>,
    /// When each revealed secret was shown, by field index.
    revealed_at: HashMap<usize, Instant>,
}

const fn kind_icon(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Text => icons::TEXT_T,
        FieldKind::Secret => icons::LOCK_SIMPLE,
        FieldKind::Url => icons::LINK,
        FieldKind::Email => icons::ENVELOPE_SIMPLE,
        FieldKind::Date => icons::CALENDAR_BLANK,
        FieldKind::Note => icons::NOTE,
    }
}

const fn kind_description(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Text => "One line, shown as typed",
        FieldKind::Secret => "Hidden until you reveal it",
        FieldKind::Url => "A web address",
        FieldKind::Email => "An email address",
        FieldKind::Date => "A day, as YYYY-MM-DD",
        FieldKind::Note => "Several lines, Markdown",
    }
}

const fn value_hint(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Text => "Value",
        FieldKind::Secret => "Secret value",
        FieldKind::Url => "https://…",
        FieldKind::Email => "name@example.com",
        FieldKind::Date => "YYYY-MM-DD",
        FieldKind::Note => "Write a note",
    }
}

/// The fields that aren't the type's own: for each of the type's labels, the first field with
/// it belongs to the type, so a custom field may share a name and still be listed (and
/// flagged).
pub fn custom_indices(fields: &[Field], template_labels: &[&str]) -> Vec<usize> {
    let template: HashSet<usize> = template_labels
        .iter()
        .filter_map(|label| fields.iter().position(|field| field.label == *label))
        .collect();
    (0..fields.len())
        .filter(|index| !template.contains(index))
        .collect()
}

/// Custom fields whose name another field of the item already has, ignoring case. The first
/// field to use a name keeps it; later ones are flagged.
pub fn duplicate_labels(fields: &[Field], custom: &[usize]) -> HashSet<usize> {
    custom
        .iter()
        .copied()
        .filter(|&index| {
            let label = fields[index].label.trim();
            !label.is_empty()
                && fields.iter().enumerate().any(|(other, field)| {
                    other != index
                        && (other < index || !custom.contains(&other))
                        && field.label.trim().eq_ignore_ascii_case(label)
                })
        })
        .collect()
}

pub fn show_custom_fields(
    ui: &mut egui::Ui,
    fields: &mut Vec<Field>,
    template_labels: &[&str],
    state: &mut CustomFields,
) {
    let custom = custom_indices(fields, template_labels);
    let duplicates = duplicate_labels(fields, &custom);
    // A field being added, opened or needing a new name gets a row; the rest are chips.
    let is_row = |index: &usize| {
        state.new_field == Some(*index) || state.open.contains(index) || duplicates.contains(index)
    };
    let (rows, chips): (Vec<usize>, Vec<usize>) = custom.iter().copied().partition(is_row);
    let chip_fields: Vec<(usize, &Field)> =
        chips.iter().map(|&index| (index, &fields[index])).collect();
    let header = show_header(ui, custom.len(), &chip_fields);
    if let Some(index) = header.opened {
        state.open.insert(index);
        ui.memory_mut(|memory| memory.request_focus(value_id(index)));
    }
    if let Some(kind) = header.added {
        fields.push(Field::custom(kind));
        let index = fields.len() - 1;
        state.new_field = Some(index);
        ui.memory_mut(|memory| memory.request_focus(label_id(index)));
    }
    let mut change = None;
    for &index in &rows {
        ui.add_space(8.0);
        let is_duplicate = duplicates.contains(&index);
        if let Some(row_change) = show_row(ui, fields, index, is_duplicate, state) {
            change = Some(row_change);
        }
    }
    match change {
        Some(RowChange::Remove(index)) => {
            fields.remove(index);
            state.revealed_at.clear();
            let shift = |kept: usize| if kept > index { kept - 1 } else { kept };
            state.new_field = state.new_field.filter(|&new| new != index).map(shift);
            state.open = state
                .open
                .iter()
                .filter(|&&open| open != index)
                .map(|&open| shift(open))
                .collect();
        }
        Some(RowChange::Move { from, to }) if from != to => {
            let field = fields.remove(from);
            fields.insert(to, field);
            state.revealed_at.clear();
            state.new_field = None;
            state.open.clear();
        }
        Some(RowChange::Keep(index)) => {
            state.new_field = None;
            state.open.remove(&index);
            state.revealed_at.remove(&index);
        }
        Some(RowChange::Move { .. }) | None => {}
    }
}

// Fixed ids rather than ones made from a `ui`: the header asks for focus from the outer `ui`,
// while the inputs live in each row's nested one.
fn label_id(index: usize) -> egui::Id {
    egui::Id::unique(("vault_custom_label", index))
}

fn value_id(index: usize) -> egui::Id {
    egui::Id::unique(("vault_custom_value", index))
}

/// What the header was asked for: a field type to add, or a chip opened for editing.
struct HeaderOutcome {
    added: Option<FieldKind>,
    opened: Option<usize>,
}

/// "Custom fields", how many there are, a chip per closed field, and the Add field menu.
fn show_header(ui: &mut egui::Ui, count: usize, chips: &[(usize, &Field)]) -> HeaderOutcome {
    let palette = Palette::of(ui);
    let mut chosen = None;
    let mut opened = None;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                ui.label(
                    egui::RichText::new("Custom fields")
                        .font(text_font(13.0, Weight::Semibold))
                        .color(palette.text_strong),
                );
                if count > 0 {
                    show_count_badge(ui, count);
                }
                if count == 0 {
                    ui.label(
                        egui::RichText::new("Anything that does not fit the fields above")
                            .font(text_font(12.0, Weight::Regular))
                            .color(palette.text_weak),
                    );
                }
                for &(index, field) in chips {
                    if show_field_chip(ui, field).clicked() {
                        opened = Some(index);
                    }
                }
            });
        },
        |ui| {
            let mut caption = egui::text::LayoutJob::default();
            for (text, font) in [
                ("+  Add field  ", text_font(13.0, Weight::Semibold)),
                (icons::CARET_DOWN, icon_font(11.0)),
            ] {
                caption.append(
                    text,
                    0.0,
                    egui::TextFormat {
                        font_id: font,
                        color: palette.accent_text,
                        valign: egui::Align::Center,
                        ..Default::default()
                    },
                );
            }
            let button = ui.add(
                egui::Button::new(caption)
                    .fill(palette.accent_soft)
                    .stroke(egui::Stroke::new(1.0, palette.accent.gamma_multiply(0.4))),
            );
            egui::Popup::menu(&button)
                .align(egui::RectAlign::BOTTOM_END)
                .gap(6.0)
                .show(|ui| chosen = show_type_menu(ui));
        },
    );
    HeaderOutcome {
        added: chosen,
        opened,
    }
}

/// A closed field: its type's icon and its name. Clicking opens its row.
fn show_field_chip(ui: &mut egui::Ui, field: &Field) -> egui::Response {
    let palette = Palette::of(ui);
    let name = match field.label.trim() {
        "" => "Unnamed field",
        name => name,
    };
    let painter = ui.painter();
    let icon = painter.layout_no_wrap(
        kind_icon(field.kind()).to_owned(),
        icon_font(12.0),
        palette.text_weak,
    );
    let text = painter.layout_no_wrap(
        name.to_owned(),
        text_font(12.0, Weight::Semibold),
        palette.text_strong,
    );
    let (padding, gap) = (8.0, 6.0);
    let width = padding * 2.0 + icon.size().x + gap + text.size().x;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let fill = if response.hovered() {
        palette.hover_tint
    } else {
        palette.tile
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6, fill);
    let icon_size = icon.size();
    painter.galley(
        egui::pos2(rect.left() + padding, rect.center().y - icon_size.y / 2.0),
        icon,
        palette.text_weak,
    );
    painter.galley(
        egui::pos2(
            rect.left() + padding + icon_size.x + gap,
            rect.center().y - text.size().y / 2.0,
        ),
        text,
        palette.text_strong,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Edit {name}"))
}

fn show_count_badge(ui: &mut egui::Ui, count: usize) {
    let palette = Palette::of(ui);
    let text = count.to_string();
    let font = mono_font(11.0, Weight::Semibold);
    let width = ui
        .painter()
        .layout_no_wrap(text.clone(), font.clone(), palette.text)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width + 12.0, 18.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 9, palette.tile);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        palette.text,
    );
}

/// The field types, two to a row, each with what it's for.
fn show_type_menu(ui: &mut egui::Ui) -> Option<FieldKind> {
    let palette = Palette::of(ui);
    let mut chosen = None;
    ui.label(
        egui::RichText::new("CHOOSE A FIELD TYPE")
            .font(mono_font(10.5, Weight::Semibold))
            .color(palette.text_weak),
    );
    ui.add_space(4.0);
    egui::Grid::new("vault_field_types")
        .num_columns(2)
        .spacing(egui::vec2(6.0, 6.0))
        .show(ui, |ui| {
            for (position, kind) in FieldKind::ALL.into_iter().enumerate() {
                if show_type_option(ui, kind) {
                    chosen = Some(kind);
                }
                if position % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    chosen
}

fn show_type_option(ui: &mut egui::Ui, kind: FieldKind) -> bool {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(MENU_OPTION_SIZE, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, kind.label()));
    let painter = ui.painter();
    if response.hovered() {
        painter.rect(
            rect,
            8,
            palette.accent_soft,
            egui::Stroke::new(1.0, palette.accent.gamma_multiply(0.5)),
            egui::StrokeKind::Inside,
        );
    }
    let tile = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        egui::vec2(28.0, 28.0),
    );
    painter.rect_filled(tile, 7, palette.tile);
    painter.text(
        tile.center(),
        egui::Align2::CENTER_CENTER,
        kind_icon(kind),
        icon_font(14.0),
        palette.accent_text,
    );
    let text_left = tile.right() + 10.0;
    painter.text(
        egui::pos2(text_left, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        kind.label(),
        text_font(13.0, Weight::Semibold),
        palette.text_strong,
    );
    painter.text(
        egui::pos2(text_left, rect.center().y + 9.0),
        egui::Align2::LEFT_CENTER,
        kind_description(kind),
        text_font(11.5, Weight::Regular),
        palette.text_weak,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

enum RowChange {
    Remove(usize),
    Move {
        from: usize,
        to: usize,
    },
    /// Enter was pressed in the row, which folds it back into a chip.
    Keep(usize),
}

/// One field's row, then any warning or hint under it.
fn show_row(
    ui: &mut egui::Ui,
    fields: &mut [Field],
    index: usize,
    is_duplicate: bool,
    state: &mut CustomFields,
) -> Option<RowChange> {
    let palette = Palette::of(ui);
    let is_new = state.new_field == Some(index);
    let reveal_left = reveal_time_left(ui, state, index);
    let stroke = if is_duplicate {
        egui::Stroke::new(1.5, palette.error)
    } else if is_new {
        egui::Stroke::new(1.5, palette.accent)
    } else {
        egui::Stroke::new(1.0, palette.border)
    };
    let mut change = None;
    let frame = egui::Frame::new()
        .fill(palette.surface)
        .stroke(stroke)
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(6, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let field = &mut fields[index];
            let row = show_row_contents(ui, index, field, reveal_left);
            if row.is_toggled {
                if reveal_left.is_some() {
                    state.revealed_at.remove(&index);
                } else {
                    state.revealed_at.insert(index, Instant::now());
                }
            }
            change = match row.action {
                Some(RowAction::Remove) => Some(RowChange::Remove(index)),
                Some(RowAction::Cancel) if is_new => Some(RowChange::Remove(index)),
                Some(RowAction::Keep) => Some(RowChange::Keep(index)),
                _ => None,
            };
        });
    if let Some(from) = frame.response.dnd_release_payload::<usize>() {
        change = Some(RowChange::Move {
            from: *from,
            to: index,
        });
    }
    if frame.response.dnd_hover_payload::<usize>().is_some() {
        let rect = frame.response.rect;
        ui.painter().hline(
            rect.x_range(),
            rect.top() - 4.0,
            egui::Stroke::new(2.0, palette.accent),
        );
    }
    if is_duplicate {
        ui.add_space(4.0);
        let label = fields[index].label.trim();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                egui::RichText::new(icons::WARNING)
                    .font(icon_font(12.0))
                    .color(palette.error),
            );
            ui.label(
                egui::RichText::new(format!(
                    "A field called \"{label}\" already exists. Rename it."
                ))
                .font(text_font(12.0, Weight::Medium))
                .color(palette.error),
            );
        });
    } else if is_new {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(
                "Press Enter to save the field, or Esc to cancel. Drag the dots to reorder.",
            )
            .font(text_font(12.0, Weight::Regular))
            .color(palette.text_weak),
        );
    }
    change
}

/// How long the secret at `index` stays shown, or `None` while it's hidden. Forgets reveals
/// that have run out, and asks to be drawn again when the next one will.
fn reveal_time_left(ui: &egui::Ui, state: &mut CustomFields, index: usize) -> Option<Duration> {
    let shown_at = *state.revealed_at.get(&index)?;
    let left = REVEAL_DURATION.checked_sub(shown_at.elapsed());
    match left {
        Some(left) if !left.is_zero() => {
            let to_next_second = Duration::from_millis(u64::from(left.subsec_millis()) + 1);
            ui.ctx().request_repaint_after(to_next_second);
            Some(left)
        }
        _ => {
            state.revealed_at.remove(&index);
            None
        }
    }
}

/// What the row's own buttons and keys asked for.
enum RowAction {
    Remove,
    /// Enter, which keeps a new row.
    Keep,
    /// Esc, which drops a new row.
    Cancel,
}

struct RowOutcome {
    is_toggled: bool,
    action: Option<RowAction>,
}

fn show_row_contents(
    ui: &mut egui::Ui,
    index: usize,
    field: &mut Field,
    reveal_left: Option<Duration>,
) -> RowOutcome {
    let kind = field.kind();
    let row_height = ui.spacing().interact_size.y;
    let mut outcome = RowOutcome {
        is_toggled: false,
        action: None,
    };
    ui.horizontal(|ui| {
        ui.set_min_height(row_height);
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.dnd_drag_source(
            ui.make_persistent_id(("vault_custom_drag", index)),
            index,
            |ui| {
                paint_grip(ui);
            },
        )
        .response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text("Drag to reorder");
        let label = ui.add(
            egui::TextEdit::singleline(&mut field.label)
                .id(label_id(index))
                .frame(egui::Frame::NONE)
                .font(text_font(13.0, Weight::Semibold))
                .hint_text("Field name")
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(LABEL_WIDTH),
        );
        ui.ctx()
            .accesskit_node_builder(label.id, |node| node.set_label("Field name"));
        show_kind_chip(ui, kind);
        let controls_width = if kind == FieldKind::Secret {
            ICON_BUTTON_SIZE * 2.0 + 96.0
        } else {
            ICON_BUTTON_SIZE + 8.0
        };
        let value_width = (ui.available_width() - controls_width).max(60.0);
        let value = show_value_input(ui, index, field, kind, reveal_left, value_width);
        let value_name = match field.label.trim() {
            "" => "Field value",
            name => name,
        };
        ui.ctx()
            .accesskit_node_builder(value.id, |node| node.set_label(value_name));
        let pressed = |key| ui.input(|input| input.key_pressed(key));
        let has_left = label.lost_focus() || value.lost_focus();
        if has_left && pressed(egui::Key::Enter) {
            outcome.action = Some(RowAction::Keep);
        } else if has_left && pressed(egui::Key::Escape) {
            outcome.action = Some(RowAction::Cancel);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let name = if field.label.trim().is_empty() {
                "this field"
            } else {
                field.label.trim()
            };
            if show_icon_button(ui, icons::X, &format!("Remove {name}")).clicked() {
                outcome.action = Some(RowAction::Remove);
            }
            if kind == FieldKind::Secret {
                let (icon, caption) = if reveal_left.is_some() {
                    (icons::EYE_SLASH, format!("Hide {name}"))
                } else {
                    (icons::EYE, format!("Show {name}"))
                };
                outcome.is_toggled = show_icon_button(ui, icon, &caption).clicked();
                if let Some(left) = reveal_left {
                    show_hides_in(ui, left);
                }
            }
        });
    });
    outcome
}

fn show_value_input(
    ui: &mut egui::Ui,
    index: usize,
    field: &mut Field,
    kind: FieldKind,
    reveal_left: Option<Duration>,
    width: f32,
) -> egui::Response {
    let id = value_id(index);
    let input = if kind == FieldKind::Note {
        egui::TextEdit::multiline(&mut field.value).desired_rows(2)
    } else {
        egui::TextEdit::singleline(&mut field.value)
            .font(egui::TextStyle::Monospace)
            .password(kind == FieldKind::Secret && reveal_left.is_none())
    };
    ui.add(
        input
            .id(id)
            .frame(egui::Frame::NONE)
            .hint_text(value_hint(kind))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(width),
    )
}

/// The drag handle: two columns of three dots.
fn paint_grip(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 18.0), egui::Sense::hover());
    for column in [-2.5_f32, 2.5] {
        for row in [-5.0_f32, 0.0, 5.0] {
            ui.painter().circle_filled(
                rect.center() + egui::vec2(column, row),
                1.4,
                palette.text_faint,
            );
        }
    }
}

/// The field's type as a small tinted chip: icon and name.
fn show_kind_chip(ui: &mut egui::Ui, kind: FieldKind) {
    show_pill(ui, Some(kind_icon(kind)), kind.label(), 6);
}

/// "Hides in 7s", while a revealed secret counts down.
fn show_hides_in(ui: &mut egui::Ui, left: Duration) {
    let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
    show_pill(ui, None, &format!("Hides in {seconds}s"), 11);
}

/// A small tinted label at a fixed height, so it never stretches to the row around it.
fn show_pill(ui: &mut egui::Ui, icon: Option<&str>, text: &str, radius: u8) {
    let palette = Palette::of(ui);
    let painter = ui.painter();
    let icon = icon
        .map(|icon| painter.layout_no_wrap(icon.to_owned(), icon_font(12.0), palette.accent_text));
    let text = painter.layout_no_wrap(
        text.to_owned(),
        text_font(11.5, Weight::Semibold),
        palette.accent_text,
    );
    let (padding, gap) = (8.0, 5.0);
    let icon_width = icon.as_ref().map_or(0.0, |icon| icon.size().x + gap);
    let width = padding * 2.0 + icon_width + text.size().x;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius, palette.accent_soft);
    let left = rect.left() + padding;
    if let Some(icon) = icon {
        let top = rect.center().y - icon.size().y / 2.0;
        painter.galley(egui::pos2(left, top), icon, palette.accent_text);
    }
    let top = rect.center().y - text.size().y / 2.0;
    painter.galley(
        egui::pos2(left + icon_width, top),
        text,
        palette.accent_text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(label: &str) -> Field {
        let mut field = Field::custom(FieldKind::Text);
        field.label = label.to_owned();
        field
    }

    #[test]
    fn a_custom_field_may_share_a_template_name_and_is_flagged() {
        let fields = vec![field("Password"), field("Support"), field("password")];
        let custom = custom_indices(&fields, &["Password", "Website"]);
        assert_eq!(custom, vec![1, 2]);
        assert_eq!(duplicate_labels(&fields, &custom), HashSet::from([2]));
    }

    #[test]
    fn the_first_custom_field_keeps_a_repeated_name() {
        let fields = vec![field("Support"), field(" support "), field("")];
        let custom = custom_indices(&fields, &[]);
        assert_eq!(duplicate_labels(&fields, &custom), HashSet::from([1]));
    }
}
