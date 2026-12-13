//! The ⌘K palette: search every tool by name or keyword and open one from the keyboard.

use eframe::egui::{self, Key, Modifiers};

use super::actions::AppAction;
use crate::components::glyph_tile::{TileSize, TileTone, paint_glyph_tile};
use crate::components::key_cap::show_key_cap;
use crate::panels::registry::{Category, ToolId, ToolMeta, search_tools};
use crate::style::fonts::{Weight, semibold_family, text_font};
use crate::style::icons::{self, icon_text};
use crate::style::paint_edge_fades;
use crate::style::palette::Palette;

const PALETTE_WIDTH: f32 = 600.0;
const RESULTS_HEIGHT: f32 = 400.0;
const ROW_HEIGHT: f32 = 52.0;
/// Room kept for the esc key cap beside the search field.
const ESC_CAP_WIDTH: f32 = 36.0;

#[derive(Default)]
pub struct CommandPalette {
    is_open: bool,
    query: String,
    selected_index: usize,
    should_focus_input: bool,
}

struct PaletteKeys {
    is_down: bool,
    is_up: bool,
    is_enter: bool,
}

impl CommandPalette {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn open(&mut self) {
        self.is_open = true;
        self.query.clear();
        self.selected_index = 0;
        self.should_focus_input = true;
    }

    fn close(&mut self) {
        self.is_open = false;
    }

    pub fn show(&mut self, ctx: &egui::Context, actions: &mut Vec<AppAction>) {
        if !self.is_open {
            return;
        }
        // Consumed before the text field runs, so arrows and Enter drive the list, not the cursor.
        let keys = ctx.input_mut(|input| PaletteKeys {
            is_down: input.consume_key(Modifiers::NONE, Key::ArrowDown),
            is_up: input.consume_key(Modifiers::NONE, Key::ArrowUp),
            is_enter: input.consume_key(Modifiers::NONE, Key::Enter),
        });
        let results = list_tools(&self.query);
        self.move_selection(&keys, results.len());

        let mut chosen: Option<ToolId> = None;
        let palette = Palette::of_context(ctx);
        let frame = egui::Frame::default()
            .fill(palette.background)
            .stroke(egui::Stroke::new(1.0, palette.border_strong))
            .corner_radius(14)
            .inner_margin(0)
            .shadow(ctx.global_style().visuals.window_shadow);
        let modal = egui::Modal::new(egui::Id::unique("command_palette"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(PALETTE_WIDTH);
                ui.spacing_mut().item_spacing.y = 0.0;
                let input = show_query_bar(ui, &mut self.query);
                if self.should_focus_input {
                    input.request_focus();
                    self.should_focus_input = false;
                }
                if input.changed() {
                    self.selected_index = 0;
                }
                show_divider(ui);
                let list = ResultList {
                    results: &results,
                    selected_index: self.selected_index,
                    is_grouped: self.query.trim().is_empty(),
                    should_scroll: keys.is_down || keys.is_up,
                };
                chosen = show_results(ui, &list, &self.query);
                show_divider(ui);
                show_footer(ui, results.len());
            });

        if keys.is_enter {
            chosen = chosen.or_else(|| results.get(self.selected_index).map(|tool| tool.id));
        }
        if let Some(id) = chosen {
            actions.push(AppAction::OpenTool(id));
            self.close();
            return;
        }
        if modal.should_close() {
            self.close();
        }
    }

    fn move_selection(&mut self, keys: &PaletteKeys, result_count: usize) {
        if result_count == 0 {
            self.selected_index = 0;
            return;
        }
        let last = result_count - 1;
        if keys.is_down {
            self.selected_index = (self.selected_index + 1).min(last);
        }
        if keys.is_up {
            self.selected_index = self.selected_index.saturating_sub(1);
        }
        self.selected_index = self.selected_index.min(last);
    }
}

/// Ranked matches for a query; with no query, every tool in sidebar order, grouped by category.
fn list_tools(query: &str) -> Vec<ToolMeta> {
    let mut tools = search_tools(query);
    if query.trim().is_empty() {
        tools.sort_by_key(|tool| {
            Category::ALL
                .iter()
                .position(|category| *category == tool.category)
        });
    }
    tools
}

struct ResultList<'a> {
    results: &'a [ToolMeta],
    selected_index: usize,
    /// With no query, tools are listed under their category; ranked results are not.
    is_grouped: bool,
    should_scroll: bool,
}

/// The search icon, a large frameless field, and the esc key that closes the palette.
fn show_query_bar(ui: &mut egui::Ui, query: &mut String) -> egui::Response {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.label(
                    icon_text(icons::MAGNIFYING_GLASS)
                        .size(19.0)
                        .color(palette.text_weak),
                );
                let field_width = ui.available_width() - ESC_CAP_WIDTH - 12.0;
                let input = ui.add(
                    egui::TextEdit::singleline(query)
                        .align(egui::Align2::LEFT_CENTER)
                        .frame(egui::Frame::NONE)
                        .hint_text("Search tools…")
                        .font(text_font(17.0, Weight::Regular))
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(field_width),
                );
                show_key_cap(ui, "esc");
                input
            })
            .inner
        })
        .inner
}

fn show_results(ui: &mut egui::Ui, list: &ResultList<'_>, query: &str) -> Option<ToolId> {
    let mut chosen = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(8, 8))
        .show(ui, |ui| {
            let output = egui::ScrollArea::vertical()
                .max_height(RESULTS_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    if list.results.is_empty() {
                        show_no_matches(ui, query);
                        return;
                    }
                    let mut previous_category = None;
                    for (index, tool) in list.results.iter().enumerate() {
                        if list.is_grouped && previous_category != Some(tool.category) {
                            show_group_label(ui, tool.category.label(), index == 0);
                            previous_category = Some(tool.category);
                        }
                        let row = ResultRow {
                            tool: *tool,
                            is_selected: index == list.selected_index,
                            should_show_category: !list.is_grouped,
                        };
                        let response = show_result_row(ui, &row);
                        if row.is_selected && list.should_scroll {
                            response.scroll_to_me(None);
                        }
                        if response.clicked() {
                            chosen = Some(tool.id);
                        }
                    }
                });
            paint_edge_fades(ui, &output, Palette::of(ui).background);
        });
    chosen
}

fn show_group_label(ui: &mut egui::Ui, text: &str, is_first: bool) {
    let palette = Palette::of(ui);
    if !is_first {
        ui.add_space(8.0);
    }
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 10,
            right: 10,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(text.to_uppercase())
                    .size(11.0)
                    .extra_letter_spacing(0.6)
                    .family(semibold_family())
                    .color(palette.text_faint),
            );
        });
}

fn show_no_matches(ui: &mut egui::Ui, query: &str) {
    let palette = Palette::of(ui);
    ui.add_space(28.0);
    ui.vertical_centered(|ui| {
        ui.label(
            egui::RichText::new(format!("No tools match “{}”", query.trim()))
                .size(14.0)
                .family(semibold_family())
                .color(palette.text_strong),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Try a word such as hash, token, uuid or json.")
                .size(12.5)
                .color(palette.text_weak),
        );
    });
    ui.add_space(28.0);
}

/// Key hints on the left, the number of results on the right.
fn show_footer(ui: &mut egui::Ui, result_count: usize) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (keys, action) in [("↑↓", "Navigate"), ("enter", "Open"), ("esc", "Close")]
                {
                    show_key_cap(ui, keys);
                    ui.label(
                        egui::RichText::new(action)
                            .size(12.0)
                            .color(palette.text_weak),
                    );
                    ui.add_space(8.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let noun = if result_count == 1 { "tool" } else { "tools" };
                    ui.label(
                        egui::RichText::new(format!("{result_count} {noun}"))
                            .size(12.0)
                            .color(palette.text_faint),
                    );
                });
            });
        });
}

fn show_divider(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0, palette.divider);
}

struct ResultRow {
    tool: ToolMeta,
    is_selected: bool,
    should_show_category: bool,
}

/// The tool's glyph tile, its name over its summary, and on the right "Open" or its category.
fn show_result_row(ui: &mut egui::Ui, row: &ResultRow) -> egui::Response {
    let palette = Palette::of(ui);
    let tool = row.tool;
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, row.is_selected, tool.name)
    });
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let fill = if row.is_selected {
        palette.accent_soft
    } else if response.hovered() {
        palette.surface_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 9, fill);
    let tile_side = TileSize::Medium.side();
    let tile = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 10.0, rect.center().y - tile_side / 2.0),
        egui::vec2(tile_side, tile_side),
    );
    let tone = if row.is_selected {
        TileTone::Solid
    } else {
        TileTone::Tinted
    };
    paint_glyph_tile(painter, tile, tool.glyph, TileSize::Medium, tone, &palette);

    let trailing = paint_trailing(painter, rect, row, &palette);
    let text_left = tile.right() + 12.0;
    let text_width = (trailing - text_left - 16.0).max(0.0);
    let name = single_line(
        painter,
        tool.name,
        text_font(14.0, Weight::Semibold),
        text_width,
        palette.text_strong,
    );
    let summary = single_line(
        painter,
        tool.summary,
        text_font(12.5, Weight::Regular),
        text_width,
        palette.text_weak,
    );
    let block_height = name.size().y + 2.0 + summary.size().y;
    let top = rect.center().y - block_height / 2.0;
    painter.galley(
        egui::pos2(text_left, top),
        name.clone(),
        palette.text_strong,
    );
    painter.galley(
        egui::pos2(text_left, top + name.size().y + 2.0),
        summary,
        palette.text_weak,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Paints the right-hand hint and returns where it starts.
fn paint_trailing(
    painter: &egui::Painter,
    rect: egui::Rect,
    row: &ResultRow,
    palette: &Palette,
) -> f32 {
    let right = egui::pos2(rect.right() - 12.0, rect.center().y);
    let (text, color, weight) = if row.is_selected {
        ("Open", palette.accent_text, Weight::Semibold)
    } else if row.should_show_category {
        (
            row.tool.category.label(),
            palette.text_faint,
            Weight::Regular,
        )
    } else {
        return right.x;
    };
    let galley = painter.layout_no_wrap(text.to_owned(), text_font(12.0, weight), color);
    let left = right.x - galley.size().x;
    painter.galley(
        egui::pos2(left, right.y - galley.size().y / 2.0),
        galley,
        color,
    );
    left
}

/// Lays out one line of text, cut with an ellipsis to fit `max_width`.
fn single_line(
    painter: &egui::Painter,
    text: &str,
    font: egui::FontId,
    max_width: f32,
    color: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    painter.layout_job(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_query_each_category_is_one_block() {
        let categories: Vec<Category> = list_tools("  ").iter().map(|tool| tool.category).collect();
        let mut blocks = categories.clone();
        blocks.dedup();
        assert_eq!(blocks, Category::ALL);
        assert_eq!(categories.len(), ToolId::ALL.len());
    }

    #[test]
    fn a_query_keeps_the_ranking() {
        assert_eq!(list_tools("jwt")[0].id, ToolId::JwtDecoder);
    }
}
