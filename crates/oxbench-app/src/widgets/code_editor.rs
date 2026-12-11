use eframe::egui;

use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;
use crate::widgets::json_highlight::{code_format, highlight_json};

/// An editable monospace text area that fills the space it is given.
pub fn show_code_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &mut String,
    hint: &str,
) -> egui::Response {
    egui::ScrollArea::both()
        .id_salt(id_salt)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(text)
                    .id_salt(id_salt)
                    .code_editor()
                    .hint_text(hint)
                    .desired_width(f32::INFINITY)
                    .min_size(ui.available_size()),
            )
        })
        .inner
}

/// Read-only monospace text sized to its content, for stacking several blocks in one scroll area.
pub fn show_code_block(ui: &mut egui::Ui, id_salt: &str, text: &str) {
    let mut read_only = text;
    ui.add(
        egui::TextEdit::multiline(&mut read_only)
            .id_salt(id_salt)
            .code_editor()
            .desired_width(f32::INFINITY)
            .desired_rows(1),
    );
}

/// Read-only monospace text that can still be selected and copied.
pub fn show_code_view(ui: &mut egui::Ui, id_salt: &str, text: &str) {
    let mut read_only = text;
    egui::ScrollArea::both()
        .id_salt(id_salt)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut read_only)
                    .id_salt(id_salt)
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .min_size(ui.available_size()),
            );
        });
}

const GUTTER_WIDTH: f32 = 52.0;
const GUTTER_GAP: f32 = 14.0;
const EDITOR_PADDING: f32 = 14.0;
const CODE_FONT_SIZE: f32 = 13.0;
const CODE_LINE_HEIGHT: f32 = 22.0;
/// Past this size, colouring every token on each frame would slow typing down.
const MAX_HIGHLIGHTED_BYTES: usize = 100_000;

/// Whether an editor colours its text as JSON.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Json,
    Plain,
}

/// A frameless JSON editor with line numbers and coloured tokens, for use inside a card.
/// Pass `&mut &str` for read-only text that can still be selected and copied.
pub fn show_json_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &mut dyn egui::TextBuffer,
    hint: &str,
) -> egui::Response {
    show_numbered_editor(ui, id_salt, text, hint, Syntax::Json)
}

/// A frameless editor with line numbers, for use inside a card.
pub fn show_numbered_editor(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &mut dyn egui::TextBuffer,
    hint: &str,
    syntax: Syntax,
) -> egui::Response {
    let palette = Palette::of(ui);
    let plain_color = match syntax {
        Syntax::Json => palette.syntax_punctuation,
        Syntax::Plain => palette.text,
    };
    let format = code_format(
        mono_font(CODE_FONT_SIZE, Weight::Regular),
        CODE_LINE_HEIGHT,
        plain_color,
    );
    let should_highlight = syntax == Syntax::Json && text.as_str().len() <= MAX_HIGHLIGHTED_BYTES;
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _wrap_width: f32| {
        let mut job = if should_highlight {
            highlight_json(buffer.as_str(), &palette, &format)
        } else {
            egui::text::LayoutJob::single_section(buffer.as_str().to_owned(), format.clone())
        };
        // Long lines scroll sideways, so each line number sits beside exactly one row.
        job.wrap.max_width = f32::INFINITY;
        ui.painter().layout_job(job)
    };
    egui::ScrollArea::both()
        .id_salt(id_salt)
        .auto_shrink(false)
        .show(ui, |ui| {
            let output = egui::TextEdit::multiline(text)
                .id_salt(id_salt)
                .code_editor()
                .hint_text(hint)
                .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                    left: margin_points(GUTTER_WIDTH + GUTTER_GAP),
                    right: margin_points(EDITOR_PADDING),
                    top: margin_points(EDITOR_PADDING),
                    bottom: margin_points(EDITOR_PADDING),
                }))
                .desired_width(f32::INFINITY)
                .min_size(ui.available_size())
                .layouter(&mut layouter)
                .show(ui);
            paint_line_numbers(ui, &output, &format, &palette);
            output.response.response
        })
        .inner
}

fn paint_line_numbers(
    ui: &egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    format: &egui::TextFormat,
    palette: &Palette,
) {
    let clip = ui.clip_rect();
    let right = output.galley_pos.x - GUTTER_GAP;
    let mut line_number = 1;
    let mut is_line_start = true;
    for row in &output.galley.rows {
        let top = output.galley_pos.y + row.pos.y;
        if is_line_start && top < clip.bottom() && top + CODE_LINE_HEIGHT > clip.top() {
            let number = ui
                .painter()
                .layout_job(egui::text::LayoutJob::single_section(
                    line_number.to_string(),
                    format.clone(),
                ));
            let position = egui::pos2(right - number.size().x, top);
            ui.painter().galley(position, number, palette.text_faint);
        }
        if is_line_start {
            line_number += 1;
        }
        is_line_start = row.ends_with_newline;
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "editor margins are small constants that fit an i8"
)]
const fn margin_points(points: f32) -> i8 {
    points as i8
}
