//! The rendered page: headings, paragraphs, lists, quotes, tables, code and diagrams.

use crate::backend::markdown::MERMAID_LANGUAGE;
use crate::backend::markdown::document::{Block, Inline, ListItem};
use eframe::egui::{self, Sense, Stroke};

use super::code_view::{HighlightCache, show_code_block};
use super::er_view::show_mermaid_block;
use super::inline_text::{TextLook, layout_inlines, show_inline_galley};
use super::scroll_rail::{RAIL_GUTTER, ScrollMetrics, show_scroll_rail};
use super::table_view::show_table;
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;

const BODY_SIZE: f32 = 14.5;
const BODY_LINE_HEIGHT: f32 = 23.0;
const BLOCK_GAP: f32 = 14.0;
const ITEM_GAP: f32 = 6.0;
const BULLET_GUTTER: f32 = 22.0;
const NUMBER_GUTTER: f32 = 30.0;
const QUOTE_BAR_WIDTH: f32 = 3.0;
const QUOTE_INDENT: f32 = 16.0;
const TASK_BOX_SIDE: f32 = 15.0;
const PAGE_MARGIN: i8 = 22;
/// A heading this close below the top of the view counts as the section being read.
const READING_LINE: f32 = 32.0;

/// What the preview keeps between frames.
#[derive(Default)]
pub struct PreviewState {
    highlights: HighlightCache,
    /// The heading to bring to the top on the next frame.
    pending_anchor: Option<String>,
    /// Where the scrollbar was dragged to, applied on the next frame.
    pending_offset: Option<f32>,
}

impl PreviewState {
    pub fn scroll_to(&mut self, anchor: String) {
        self.pending_anchor = Some(anchor);
    }

    pub fn forget_document(&mut self) {
        self.highlights.clear();
    }
}

/// What happened while drawing the page.
#[derive(Default)]
pub struct PreviewOutput {
    pub clicked_link: Option<String>,
    /// The heading at or above the top of the view, which is the section being read.
    pub current_anchor: Option<String>,
    /// A heading that was asked for but isn't in the document.
    pub missing_anchor: Option<String>,
    /// How far through the page the reader is, from 0 to 1.
    pub read_fraction: f32,
}

/// Draws the page. `section_anchors` are the headings marked on the scrollbar.
pub fn show_preview(
    ui: &mut egui::Ui,
    blocks: &[Block],
    section_anchors: &[&str],
    state: &mut PreviewState,
) -> PreviewOutput {
    let palette = Palette::of(ui);
    let mut renderer = Renderer {
        palette,
        highlights: &mut state.highlights,
        pending_anchor: state.pending_anchor.take(),
        heading_tops: Vec::new(),
        clicked_link: None,
        quote_depth: 0,
    };
    let mut scroll_area = egui::ScrollArea::vertical()
        .id_salt("markdown_preview_scroll")
        .auto_shrink(false)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    if let Some(offset) = state.pending_offset.take() {
        scroll_area = scroll_area.vertical_scroll_offset(offset);
    }
    let scrolled = scroll_area.show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(page_margin())
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                renderer.show_blocks(ui, blocks, BLOCK_GAP);
            });
    });
    let view = scrolled.inner_rect;
    let metrics = ScrollMetrics {
        offset: scrolled.state.clamped_offset().y,
        view_height: view.height(),
        content_height: scrolled.content_size.y,
    };
    let page_top = view.top() - metrics.offset;
    let section_tops: Vec<f32> = renderer
        .heading_tops
        .iter()
        .filter(|(anchor, _)| section_anchors.contains(&anchor.as_str()))
        .map(|(_, top)| top - page_top)
        .collect();
    if let Some(offset) = show_scroll_rail(ui, view, metrics, &section_tops) {
        state.pending_offset = Some(offset);
        ui.ctx().request_repaint();
    }
    let current_anchor = renderer
        .heading_tops
        .iter()
        .take_while(|(_, top)| *top <= view.top() + READING_LINE)
        .last()
        .or(renderer.heading_tops.first())
        .map(|(anchor, _)| anchor.clone());
    PreviewOutput {
        clicked_link: renderer.clicked_link,
        current_anchor,
        missing_anchor: renderer.pending_anchor,
        read_fraction: metrics.read_fraction(),
    }
}

/// Short Markdown, such as a vault item's notes, drawn straight into `ui` with no scrolling,
/// scrollbar or page margins. Returns a link the user clicked.
pub fn show_inline_markdown(
    ui: &mut egui::Ui,
    blocks: &[Block],
    state: &mut PreviewState,
) -> Option<String> {
    let mut renderer = Renderer {
        palette: Palette::of(ui),
        highlights: &mut state.highlights,
        pending_anchor: None,
        heading_tops: Vec::new(),
        clicked_link: None,
        quote_depth: 0,
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        renderer.show_blocks(ui, blocks, BLOCK_GAP);
    });
    renderer.clicked_link
}

/// The page's padding, wider on the right where the scrollbar sits.
fn page_margin() -> egui::Margin {
    egui::Margin {
        left: PAGE_MARGIN,
        right: PAGE_MARGIN + RAIL_GUTTER,
        top: PAGE_MARGIN,
        bottom: PAGE_MARGIN,
    }
}

struct Renderer<'a> {
    palette: Palette,
    highlights: &'a mut HighlightCache,
    pending_anchor: Option<String>,
    heading_tops: Vec<(String, f32)>,
    clicked_link: Option<String>,
    quote_depth: usize,
}

impl Renderer<'_> {
    fn body_look(&self) -> TextLook {
        TextLook {
            size: BODY_SIZE,
            weight: Weight::Regular,
            color: if self.quote_depth > 0 {
                self.palette.text_weak
            } else {
                self.palette.text
            },
            line_height: BODY_LINE_HEIGHT,
        }
    }

    fn show_blocks(&mut self, ui: &mut egui::Ui, blocks: &[Block], gap: f32) {
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 {
                ui.add_space(gap);
            }
            self.show_block(ui, block, index == 0);
        }
    }

    fn show_block(&mut self, ui: &mut egui::Ui, block: &Block, is_first: bool) {
        match block {
            Block::Heading {
                level,
                anchor,
                content,
            } => self.show_heading(ui, *level, anchor, content, is_first),
            Block::Paragraph(content) => self.show_text(ui, content, self.body_look()),
            Block::List { start, items } => self.show_list(ui, *start, items),
            Block::Quote(blocks) => self.show_quote(ui, blocks),
            Block::Code { language, text } if language == MERMAID_LANGUAGE => {
                show_mermaid_block(ui, text);
            }
            Block::Code { language, text } => show_code_block(ui, self.highlights, language, text),
            Block::Table(table) => {
                if let Some(link) = show_table(ui, table, self.body_look()) {
                    self.clicked_link = Some(link);
                }
            }
            Block::Rule => {
                ui.add_space(4.0);
                paint_divider(ui, &self.palette);
                ui.add_space(4.0);
            }
            Block::Html(html) => {
                ui.label(
                    egui::RichText::new(html.trim_end())
                        .font(mono_font(12.5, Weight::Regular))
                        .color(self.palette.text_weak),
                );
            }
            Block::Footnote { label, blocks } => self.show_footnote(ui, label, blocks),
        }
    }

    fn show_text(&mut self, ui: &mut egui::Ui, content: &[Inline], look: TextLook) {
        let laid_out = layout_inlines(ui, content, look, ui.available_width());
        if let Some(link) = show_inline_galley(ui, &laid_out) {
            self.clicked_link = Some(link);
        }
    }

    fn show_heading(
        &mut self,
        ui: &mut egui::Ui,
        level: u8,
        anchor: &str,
        content: &[Inline],
        is_first: bool,
    ) {
        let (size, weight, line_height) = match level {
            1 => (27.0, Weight::Bold, 36.0),
            2 => (20.0, Weight::Semibold, 28.0),
            3 => (16.5, Weight::Semibold, 24.0),
            _ => (14.5, Weight::Semibold, 22.0),
        };
        if level <= 2 && !is_first {
            ui.add_space(10.0);
            if level == 2 {
                paint_divider(ui, &self.palette);
                ui.add_space(18.0);
            }
        } else if !is_first {
            ui.add_space(6.0);
        }
        let look = TextLook {
            size,
            weight,
            color: self.palette.text_strong,
            line_height,
        };
        let top = ui.cursor().top();
        self.show_text(ui, content, look);
        let rect = egui::Rect::from_min_max(
            egui::pos2(ui.min_rect().left(), top),
            egui::pos2(ui.max_rect().right(), ui.cursor().top()),
        );
        if self.pending_anchor.as_deref() == Some(anchor) {
            ui.scroll_to_rect(rect.expand(f32::from(PAGE_MARGIN)), Some(egui::Align::TOP));
            self.pending_anchor = None;
        }
        self.heading_tops.push((anchor.to_owned(), top));
    }

    fn show_list(&mut self, ui: &mut egui::Ui, start: Option<u64>, items: &[ListItem]) {
        let gutter = if start.is_some() {
            NUMBER_GUTTER
        } else {
            BULLET_GUTTER
        };
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                ui.add_space(ITEM_GAP);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let (marker, _) =
                    ui.allocate_exact_size(egui::vec2(gutter, BODY_LINE_HEIGHT), Sense::hover());
                let number = start.map(|first| first + index as u64);
                self.paint_list_marker(ui, marker, number, item.checked);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.set_width(ui.available_width());
                    self.show_blocks(ui, &item.blocks, ITEM_GAP);
                });
            });
        }
    }

    fn paint_list_marker(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        number: Option<u64>,
        checked: Option<bool>,
    ) {
        let painter = ui.painter();
        let color = self.body_look().color;
        if let Some(is_checked) = checked {
            let box_rect = egui::Rect::from_center_size(
                egui::pos2(rect.left() + TASK_BOX_SIDE / 2.0, rect.center().y),
                egui::vec2(TASK_BOX_SIDE, TASK_BOX_SIDE),
            );
            paint_task_box(painter, box_rect, is_checked, &self.palette);
            return;
        }
        let (text, font, anchor) = match number {
            Some(number) => (
                format!("{number}."),
                text_font(BODY_SIZE, Weight::Medium),
                egui::pos2(rect.right() - 8.0, rect.center().y),
            ),
            None => (
                "•".to_owned(),
                text_font(BODY_SIZE, Weight::Bold),
                egui::pos2(rect.left() + 5.0, rect.center().y),
            ),
        };
        let align = if number.is_some() {
            egui::Align2::RIGHT_CENTER
        } else {
            egui::Align2::LEFT_CENTER
        };
        painter.text(anchor, align, text, font, color);
    }

    fn show_quote(&mut self, ui: &mut egui::Ui, blocks: &[Block]) {
        self.quote_depth += 1;
        let response = ui.horizontal_top(|ui| {
            ui.add_space(QUOTE_BAR_WIDTH + QUOTE_INDENT);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(ui.available_width());
                self.show_blocks(ui, blocks, BLOCK_GAP);
            });
        });
        self.quote_depth -= 1;
        let rect = response.response.rect;
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(QUOTE_BAR_WIDTH, rect.height()));
        ui.painter().rect_filled(bar, 2, self.palette.border_strong);
    }

    fn show_footnote(&mut self, ui: &mut egui::Ui, label: &str, blocks: &[Block]) {
        ui.horizontal_top(|ui| {
            ui.label(
                egui::RichText::new(format!("[{label}]"))
                    .font(text_font(13.0, Weight::Semibold))
                    .color(self.palette.text_weak),
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(ui.available_width());
                self.show_blocks(ui, blocks, ITEM_GAP);
            });
        });
    }
}

fn paint_divider(ui: &mut egui::Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0, palette.divider),
    );
}

fn paint_task_box(painter: &egui::Painter, rect: egui::Rect, is_checked: bool, palette: &Palette) {
    if !is_checked {
        painter.rect_stroke(
            rect,
            4,
            Stroke::new(1.3, palette.border_strong),
            egui::StrokeKind::Inside,
        );
        return;
    }
    painter.rect_filled(rect, 4, palette.accent);
    let check = [
        rect.left_top() + egui::vec2(3.5, 7.5),
        rect.left_top() + egui::vec2(6.5, 10.5),
        rect.left_top() + egui::vec2(11.5, 4.5),
    ];
    painter.add(egui::Shape::line(
        check.to_vec(),
        Stroke::new(1.8, palette.on_accent),
    ));
}
