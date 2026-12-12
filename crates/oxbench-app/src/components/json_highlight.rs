//! Colours JSON text by token: keys, strings, numbers, literals and punctuation.

use eframe::egui::{self, Color32, FontId, text::LayoutJob};

use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const BLOCK_FONT_SIZE: f32 = 13.0;
const BLOCK_LINE_HEIGHT: f32 = 22.0;

/// Read-only, selectable JSON with coloured tokens, wrapping to the space it is given.
pub fn show_json_block(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let palette = Palette::of(ui);
    let format = code_format(
        mono_font(BLOCK_FONT_SIZE, Weight::Regular),
        BLOCK_LINE_HEIGHT,
        palette.text,
    );
    let mut job = highlight_json(text, &palette, &format);
    job.wrap.max_width = ui.available_width();
    job.wrap.break_anywhere = true;
    ui.add(egui::Label::new(job).selectable(true))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    Key,
    String,
    Number,
    Bool,
    Null,
    Punctuation,
}

impl Token {
    const fn color(self, palette: &Palette) -> Color32 {
        match self {
            Token::Key => palette.syntax_key,
            Token::String => palette.syntax_string,
            Token::Number => palette.syntax_number,
            Token::Bool => palette.syntax_bool,
            Token::Null => palette.syntax_null,
            Token::Punctuation => palette.syntax_punctuation,
        }
    }
}

/// Lays out `text` in one colour per token. Text that is not JSON still gets a best effort.
pub fn highlight_json(text: &str, palette: &Palette, format: &egui::TextFormat) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut start = 0;
    while start < text.len() {
        let (token, end) = next_token(text, start);
        job.append(
            &text[start..end],
            0.0,
            egui::TextFormat {
                color: token.color(palette),
                ..format.clone()
            },
        );
        start = end;
    }
    job
}

/// A text format for code: monospace with roomy lines.
pub fn code_format(font_id: FontId, line_height: f32, color: Color32) -> egui::TextFormat {
    egui::TextFormat {
        font_id,
        color,
        line_height: Some(line_height),
        ..Default::default()
    }
}

fn next_token(text: &str, start: usize) -> (Token, usize) {
    let rest = &text[start..];
    let Some(first) = rest.chars().next() else {
        return (Token::Punctuation, text.len());
    };
    if first == '"' {
        let end = start + string_length(rest);
        let token = if is_followed_by_colon(&text[end..]) {
            Token::Key
        } else {
            Token::String
        };
        return (token, end);
    }
    if first == '-' || first.is_ascii_digit() {
        return (Token::Number, start + run_length(rest, is_number_char));
    }
    for (literal, token) in [
        ("true", Token::Bool),
        ("false", Token::Bool),
        ("null", Token::Null),
    ] {
        if rest.starts_with(literal) {
            return (token, start + literal.len());
        }
    }
    (Token::Punctuation, start + punctuation_length(rest))
}

/// The length of a string literal, quotes included. An unclosed string runs to the end of its line.
fn string_length(rest: &str) -> usize {
    let mut is_escaped = false;
    for (index, character) in rest.char_indices().skip(1) {
        match character {
            '\n' => return index,
            '"' if !is_escaped => return index + 1,
            '\\' => is_escaped = !is_escaped,
            _ => is_escaped = false,
        }
    }
    rest.len()
}

fn is_followed_by_colon(rest: &str) -> bool {
    rest.trim_start().starts_with(':')
}

const fn is_number_char(character: char) -> bool {
    matches!(character, '0'..='9' | '-' | '+' | '.' | 'e' | 'E')
}

fn run_length(rest: &str, should_continue: impl Fn(char) -> bool) -> usize {
    rest.char_indices()
        .find(|&(_, character)| !should_continue(character))
        .map_or(rest.len(), |(index, _)| index)
}

/// Everything up to the next token that has its own colour, and at least one character.
fn punctuation_length(rest: &str) -> usize {
    let first_length = rest.chars().next().map_or(0, char::len_utf8);
    let tail = &rest[first_length..];
    let next_start = tail
        .char_indices()
        .find(|&(index, character)| {
            matches!(character, '"' | '-' | '0'..='9')
                || ["true", "false", "null"]
                    .iter()
                    .any(|literal| tail[index..].starts_with(literal))
        })
        .map_or(tail.len(), |(index, _)| index);
    first_length + next_start
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::palette::LIGHT;

    fn tokens(text: &str) -> Vec<(String, Color32)> {
        let format = code_format(FontId::monospace(13.0), 20.0, Color32::WHITE);
        let job = highlight_json(text, &LIGHT, &format);
        job.sections
            .iter()
            .map(|section| {
                (
                    job.text[section.byte_range.start.0..section.byte_range.end.0].to_owned(),
                    section.format.color,
                )
            })
            .collect()
    }

    #[test]
    fn colours_keys_apart_from_string_values() {
        let parts = tokens(r#"{"name": "Ada", "age": -4.5e2, "ok": true, "x": null}"#);
        let color_of = |piece: &str| {
            parts
                .iter()
                .find(|(text, _)| text == piece)
                .map(|(_, color)| *color)
        };
        assert_eq!(color_of(r#""name""#), Some(LIGHT.syntax_key));
        assert_eq!(color_of(r#""Ada""#), Some(LIGHT.syntax_string));
        assert_eq!(color_of("-4.5e2"), Some(LIGHT.syntax_number));
        assert_eq!(color_of("true"), Some(LIGHT.syntax_bool));
        assert_eq!(color_of("null"), Some(LIGHT.syntax_null));
    }

    #[test]
    fn keeps_every_character_once() {
        let text = "{\"a\\\"b\": [1, \"é\"],\n \"open";
        let joined: String = tokens(text).into_iter().map(|(piece, _)| piece).collect();
        assert_eq!(joined, text);
    }
}
