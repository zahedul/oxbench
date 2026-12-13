//! Fenced code blocks: a dark panel with the code coloured by its language.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;

use eframe::egui::{self, Color32};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Theme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::style::fonts::{Weight, mono_font};

const THEME_NAME: &str = "base16-eighties.dark";
/// The panel stays dark in both app themes, as code editors and the design show it.
const PANEL_FILL: Color32 = Color32::from_rgb(0x1F, 0x26, 0x24);
const PANEL_STROKE: Color32 = Color32::from_rgb(0x2E, 0x38, 0x35);
const PLAIN_CODE_COLOR: Color32 = Color32::from_rgb(0xE6, 0xED, 0xF3);
const LABEL_COLOR: Color32 = Color32::from_rgb(0x9A, 0xA4, 0xAB);
const CODE_SIZE: f32 = 13.0;
const CODE_LINE_HEIGHT: f32 = 21.0;
const PANEL_PADDING: i8 = 16;
const PANEL_RADIUS: u8 = 10;
/// Past this size colouring costs more than it helps; the code is shown plain.
const MAX_HIGHLIGHTED_BYTES: usize = 60_000;

/// Coloured code, kept between frames because colouring a large block takes milliseconds.
#[derive(Default)]
pub struct HighlightCache {
    jobs: HashMap<u64, egui::text::LayoutJob>,
}

impl HighlightCache {
    pub fn clear(&mut self) {
        self.jobs.clear();
    }

    fn job_for(&mut self, language: &str, code: &str) -> egui::text::LayoutJob {
        let mut hasher = DefaultHasher::new();
        (language, code).hash(&mut hasher);
        self.jobs
            .entry(hasher.finish())
            .or_insert_with(|| highlight(language, code))
            .clone()
    }
}

pub fn show_code_block(ui: &mut egui::Ui, cache: &mut HighlightCache, language: &str, code: &str) {
    let job = cache.job_for(language, code.trim_end_matches('\n'));
    egui::Frame::new()
        .fill(PANEL_FILL)
        .stroke(egui::Stroke::new(1.0, PANEL_STROKE))
        .corner_radius(PANEL_RADIUS)
        .inner_margin(egui::Margin::same(PANEL_PADDING))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top_right = ui.max_rect().right_top();
            egui::ScrollArea::horizontal()
                .id_salt(("markdown_code", code.len(), code.get(..40)))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add(egui::Label::new(job).extend());
                });
            if !language.is_empty() {
                ui.painter().text(
                    top_right,
                    egui::Align2::RIGHT_TOP,
                    language,
                    mono_font(11.5, Weight::Medium),
                    LABEL_COLOR,
                );
            }
        });
}

fn highlight(language: &str, code: &str) -> egui::text::LayoutJob {
    let syntaxes = syntax_set();
    let syntax = (!language.is_empty() && code.len() <= MAX_HIGHLIGHTED_BYTES)
        .then(|| syntaxes.find_syntax_by_token(language))
        .flatten();
    let Some(syntax) = syntax else {
        return plain_job(code);
    };
    let mut highlighter = HighlightLines::new(syntax, theme());
    let mut job = egui::text::LayoutJob::default();
    for line in LinesWithEndings::from(code) {
        let Ok(ranges) = highlighter.highlight_line(line, syntaxes) else {
            return plain_job(code);
        };
        for (style, text) in ranges {
            let color =
                Color32::from_rgb(style.foreground.r, style.foreground.g, style.foreground.b);
            let weight = if style.font_style.contains(FontStyle::BOLD) {
                Weight::Bold
            } else {
                Weight::Regular
            };
            let mut format = code_format(color, weight);
            format.italics = style.font_style.contains(FontStyle::ITALIC);
            job.append(text, 0.0, format);
        }
    }
    job
}

fn plain_job(code: &str) -> egui::text::LayoutJob {
    egui::text::LayoutJob::single_section(
        code.to_owned(),
        code_format(PLAIN_CODE_COLOR, Weight::Regular),
    )
}

fn code_format(color: Color32, weight: Weight) -> egui::TextFormat {
    egui::TextFormat {
        font_id: mono_font(CODE_SIZE, weight),
        line_height: Some(CODE_LINE_HEIGHT),
        color,
        ..Default::default()
    }
}

fn syntax_set() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme() -> &'static Theme {
    static THEME: OnceLock<Theme> = OnceLock::new();
    THEME.get_or_init(|| {
        let mut themes = ThemeSet::load_defaults().themes;
        themes.remove(THEME_NAME).unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section_colors(job: &egui::text::LayoutJob) -> Vec<Color32> {
        job.sections
            .iter()
            .map(|section| section.format.color)
            .collect()
    }

    #[test]
    fn known_languages_get_several_colours() {
        let job = highlight("sql", "SELECT id FROM users WHERE id = 1;\n");
        let mut colors = section_colors(&job);
        colors.dedup();
        assert!(colors.len() > 2, "{colors:?}");
        assert_eq!(job.text, "SELECT id FROM users WHERE id = 1;\n");
    }

    #[test]
    fn unknown_or_missing_languages_stay_plain() {
        for language in ["", "no-such-language"] {
            let job = highlight(language, "a := b\n");
            assert_eq!(section_colors(&job), [PLAIN_CODE_COLOR]);
        }
    }
}
