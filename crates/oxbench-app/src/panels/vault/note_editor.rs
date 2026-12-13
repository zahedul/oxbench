//! The secure note's editor: a Markdown text box under a toolbar that wraps the selection in
//! bold, italic or code, or turns the selected lines into a list.

use eframe::egui;
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;

use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;

const NOTE_ROWS: usize = 12;

#[derive(Clone, Copy)]
enum Format {
    Bold,
    Italic,
    Code,
    Bullets,
    Numbers,
}

impl Format {
    const ALL: [Self; 5] = [
        Self::Bold,
        Self::Italic,
        Self::Code,
        Self::Bullets,
        Self::Numbers,
    ];

    const fn caption(self) -> &'static str {
        match self {
            Self::Bold => "B",
            Self::Italic => "I",
            Self::Code => "</>",
            Self::Bullets => "•",
            Self::Numbers => "1.",
        }
    }

    const fn description(self) -> &'static str {
        match self {
            Self::Bold => "Bold",
            Self::Italic => "Italic",
            Self::Code => "Code",
            Self::Bullets => "Bulleted list",
            Self::Numbers => "Numbered list",
        }
    }
}

/// Returns the text box's response, so the caller can name it after its caption.
pub fn show_note_editor(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &mut String,
    hint: &str,
) -> egui::Response {
    let palette = Palette::of(ui);
    let id = ui.make_persistent_id(id_salt);
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let stroke = if has_focus {
        ui.visuals().selection.stroke
    } else {
        ui.visuals().widgets.inactive.bg_stroke
    };
    egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke(stroke)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if let Some(format) = show_toolbar(ui) {
                apply_format(ui.ctx(), id, text, format);
            }
            let (line, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter().rect_filled(line, 0.0, palette.border);
            ui.add(
                egui::TextEdit::multiline(text)
                    .id(id)
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(14, 12)))
                    .font(egui::TextStyle::Monospace)
                    .hint_text(hint)
                    .desired_rows(NOTE_ROWS)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner
}

fn show_toolbar(ui: &mut egui::Ui) -> Option<Format> {
    let palette = Palette::of(ui);
    let mut chosen = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for format in Format::ALL {
                        let weight = if matches!(format, Format::Bold) {
                            Weight::Bold
                        } else {
                            Weight::Medium
                        };
                        let caption = egui::RichText::new(format.caption())
                            .font(text_font(12.5, weight))
                            .color(palette.text_strong);
                        let caption = if matches!(format, Format::Italic) {
                            caption.italics()
                        } else {
                            caption
                        };
                        let button = egui::Button::new(caption)
                            .fill(palette.tile)
                            .stroke(egui::Stroke::NONE)
                            .min_size(egui::vec2(30.0, 26.0));
                        if ui.add(button).on_hover_text(format.description()).clicked() {
                            chosen = Some(format);
                        }
                    }
                },
                |ui| {
                    ui.label(
                        egui::RichText::new("MARKDOWN")
                            .font(mono_font(10.5, Weight::Semibold))
                            .color(palette.text_weak),
                    );
                },
            );
        });
    chosen
}

/// Formats the selection the text box last had, then selects the result and focuses the box
/// again, as clicking the toolbar took the focus away.
fn apply_format(ctx: &egui::Context, id: egui::Id, text: &mut String, format: Format) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let length = text.chars().count();
    let (start, end) = state.cursor.char_range().map_or((length, length), |range| {
        let (first, second) = (range.primary.index.0, range.secondary.index.0);
        (first.min(second), first.max(second))
    });
    let (formatted, selection_start, selection_end) = format_markdown(text, start, end, format);
    *text = formatted;
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(selection_start),
        CCursor::new(selection_end),
    )));
    state.store(ctx, id);
    ctx.memory_mut(|memory| memory.request_focus(id));
}

/// The text with `format` applied to the characters `start..end`, and the new selection.
fn format_markdown(text: &str, start: usize, end: usize, format: Format) -> (String, usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    let end = end.min(chars.len());
    let start = start.min(end);
    let marker = match format {
        Format::Bold => "**",
        Format::Italic => "_",
        Format::Code => "`",
        Format::Bullets | Format::Numbers => return format_lines(&chars, start, end, format),
    };
    let marker_length = marker.chars().count();
    let mut formatted: String = chars[..start].iter().collect();
    formatted.push_str(marker);
    formatted.extend(&chars[start..end]);
    formatted.push_str(marker);
    formatted.extend(&chars[end..]);
    (formatted, start + marker_length, end + marker_length)
}

/// Puts "- " or "1. ", "2. "… in front of every line the selection touches.
fn format_lines(
    chars: &[char],
    start: usize,
    end: usize,
    format: Format,
) -> (String, usize, usize) {
    let line_start = chars[..start]
        .iter()
        .rposition(|&character| character == '\n')
        .map_or(0, |newline| newline + 1);
    let line_end = chars[end..]
        .iter()
        .position(|&character| character == '\n')
        .map_or(chars.len(), |offset| end + offset);
    let selected: String = chars[line_start..line_end].iter().collect();
    let listed: Vec<String> = selected
        .split('\n')
        .enumerate()
        .map(|(number, line)| match format {
            Format::Numbers => format!("{}. {line}", number + 1),
            _ => format!("- {line}"),
        })
        .collect();
    let listed = listed.join("\n");
    let mut formatted: String = chars[..line_start].iter().collect();
    formatted.push_str(&listed);
    formatted.extend(&chars[line_end..]);
    (formatted, line_start, line_start + listed.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_wraps_the_selection_and_keeps_it_selected() {
        let (text, start, end) = format_markdown("keep it safe", 5, 7, Format::Bold);
        assert_eq!(text, "keep **it** safe");
        assert_eq!((start, end), (7, 9));
    }

    #[test]
    fn code_with_nothing_selected_leaves_the_cursor_between_the_marks() {
        let (text, start, end) = format_markdown("run ", 4, 4, Format::Code);
        assert_eq!(text, "run ``");
        assert_eq!((start, end), (5, 5));
    }

    #[test]
    fn lists_cover_every_line_the_selection_touches() {
        let (text, ..) = format_markdown("Codes:\nA8F3\n9QZP", 9, 14, Format::Numbers);
        assert_eq!(text, "Codes:\n1. A8F3\n2. 9QZP");
        let (text, ..) = format_markdown("one\ntwo", 1, 1, Format::Bullets);
        assert_eq!(text, "- one\ntwo");
    }

    #[test]
    fn indexes_count_characters_not_bytes() {
        let (text, ..) = format_markdown("café ok", 5, 7, Format::Italic);
        assert_eq!(text, "café _ok_");
    }
}
