//! Styled runs of text laid out as one wrapped paragraph, with clickable links.

use std::ops::Range;
use std::sync::Arc;

use crate::backend::markdown::document::{Inline, plain_text};
use eframe::egui::{self, Color32, Role, Sense, Stroke, WidgetInfo};

use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;

/// How a block's text looks before inline styles such as bold or code apply.
#[derive(Clone, Copy, Debug)]
pub struct TextLook {
    pub size: f32,
    pub weight: Weight,
    pub color: Color32,
    pub line_height: f32,
}

/// A laid-out paragraph and where its links are, by character.
pub struct InlineGalley {
    pub galley: Arc<egui::Galley>,
    links: Vec<(Range<usize>, String)>,
    accessible_text: String,
}

const CODE_SIZE_RATIO: f32 = 0.9;

pub fn layout_inlines(
    ui: &egui::Ui,
    inlines: &[Inline],
    look: TextLook,
    wrap_width: f32,
) -> InlineGalley {
    let palette = Palette::of(ui);
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let mut links = Vec::new();
    let mut char_count = 0;
    for inline in inlines {
        let text = if inline.style.is_image {
            format!("[Image: {}]", inline.text)
        } else {
            inline.text.clone()
        };
        let length = text.chars().count();
        if let Some(link) = &inline.link {
            links.push((char_count..char_count + length, link.clone()));
        }
        char_count += length;
        job.append(&text, 0.0, run_format(inline, look, &palette));
    }
    InlineGalley {
        galley: ui.painter().layout_job(job),
        links,
        accessible_text: plain_text(inlines),
    }
}

fn run_format(inline: &Inline, look: TextLook, palette: &Palette) -> egui::TextFormat {
    let style = inline.style;
    let weight = if style.is_bold {
        Weight::Bold
    } else {
        look.weight
    };
    let mut format = egui::TextFormat {
        font_id: text_font(look.size, weight),
        line_height: Some(look.line_height),
        color: look.color,
        italics: style.is_italic || style.is_image,
        valign: egui::Align::Center,
        ..Default::default()
    };
    if style.is_code {
        format.font_id = mono_font(look.size * CODE_SIZE_RATIO, Weight::Medium);
        format.background = palette.track;
        format.color = palette.text_strong;
    }
    if style.is_image {
        format.color = palette.text_weak;
    }
    if style.is_strikethrough {
        format.strikethrough = Stroke::new(1.0, format.color);
    }
    if inline.link.is_some() {
        format.color = palette.accent_text;
        format.underline = Stroke::new(1.0, palette.accent_text.gamma_multiply(0.6));
    }
    format
}

/// Draws a laid-out paragraph at the next position. Returns the link clicked, if any.
pub fn show_inline_galley(ui: &mut egui::Ui, laid_out: &InlineGalley) -> Option<String> {
    let sense = if laid_out.links.is_empty() {
        Sense::hover()
    } else {
        Sense::click()
    };
    let (rect, response) = ui.allocate_exact_size(laid_out.galley.size(), sense);
    paint_inline_galley(ui, laid_out, rect.min, &response)
}

/// Paints at `origin` and handles links under the pointer of `response`, which must cover it.
pub fn paint_inline_galley(
    ui: &egui::Ui,
    laid_out: &InlineGalley,
    origin: egui::Pos2,
    response: &egui::Response,
) -> Option<String> {
    let text = laid_out.accessible_text.clone();
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
    ui.painter()
        .galley(origin, laid_out.galley.clone(), Color32::PLACEHOLDER);
    let hovered_link = response
        .hover_pos()
        .and_then(|pointer| link_at(laid_out, pointer - origin));
    let link = hovered_link?;
    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    let response = response.clone().on_hover_text_at_pointer(link);
    response.clicked().then(|| link.to_owned())
}

fn link_at(laid_out: &InlineGalley, offset: egui::Vec2) -> Option<&str> {
    let galley = &laid_out.galley;
    if !galley.rect.contains(offset.to_pos2()) {
        return None;
    }
    let index = galley.cursor_from_pos(offset).index.0;
    // The cursor sits between characters; the glyph under the pointer starts at or before it.
    let glyph_start = galley.pos_from_cursor(galley.cursor_from_pos(offset));
    let under_pointer = if offset.x < glyph_start.min.x && index > 0 {
        index - 1
    } else {
        index
    };
    laid_out
        .links
        .iter()
        .find(|(range, _)| range.contains(&under_pointer))
        .map(|(_, link)| link.as_str())
}
