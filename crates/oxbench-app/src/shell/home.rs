//! The start screen: favorites, recent tools, then every tool grouped by category, as compact
//! cards that open on click.

use eframe::egui::{self, Align2, FontId, Role, Sense, WidgetInfo};

use super::ShellAction;
use crate::registry::{Category, ToolMeta, list_tools_in};
use crate::style::fonts::{icon_font, semibold_family};
use crate::style::icons;
use crate::style::palette::Palette;
use crate::widgets::nav_row::show_section_label;
use crate::workspace::Workspace;

const CONTENT_MAX_WIDTH: f32 = 1080.0;
const CARD_MIN_WIDTH: f32 = 230.0;
const CARD_HEIGHT: f32 = 54.0;
const CARD_GAP: f32 = 8.0;
const CARD_RADIUS: u8 = 8;
const CARD_PADDING_X: f32 = 12.0;
const CARD_TEXT_X: f32 = 36.0;

pub fn show_home(ui: &mut egui::Ui, workspace: &Workspace, actions: &mut Vec<ShellAction>) {
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            let favorites: Vec<ToolMeta> = workspace.favorites.iter().map(|id| id.meta()).collect();
            show_card_section(ui, Some(icons::STAR), "Favorites", &favorites, actions);
            let recent: Vec<ToolMeta> = workspace.recent.iter().map(|id| id.meta()).collect();
            show_card_section(ui, Some(icons::CLOCK_HISTORY), "Recent", &recent, actions);
            for category in Category::ALL {
                let tools: Vec<ToolMeta> = list_tools_in(category).collect();
                show_card_section(ui, None, category.label(), &tools, actions);
            }
            ui.add_space(12.0);
        });
}

fn show_card_section(
    ui: &mut egui::Ui,
    icon: Option<&str>,
    title: &str,
    tools: &[ToolMeta],
    actions: &mut Vec<ShellAction>,
) {
    if tools.is_empty() {
        return;
    }
    show_section_label(ui, icon, title);
    let card_width = fit_card_width(ui.available_width().min(CONTENT_MAX_WIDTH));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(CARD_GAP, CARD_GAP);
        for tool in tools {
            if show_tool_card(ui, *tool, card_width).clicked() {
                actions.push(ShellAction::OpenTool(tool.id));
            }
        }
    });
}

/// Fills the row with as many cards as fit at their minimum width, sharing the spare room.
fn fit_card_width(available: f32) -> f32 {
    let columns = ((available + CARD_GAP) / (CARD_MIN_WIDTH + CARD_GAP))
        .floor()
        .max(1.0);
    ((available - CARD_GAP * (columns - 1.0)) / columns).floor()
}

fn show_tool_card(ui: &mut egui::Ui, tool: ToolMeta, width: f32) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, CARD_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tool.name));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (fill, border) = if response.hovered() {
        (palette.surface, palette.border_strong)
    } else {
        (palette.background, palette.border)
    };
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        CARD_RADIUS,
        fill,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        egui::pos2(rect.left() + CARD_PADDING_X, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        tool.icon,
        icon_font(16.0),
        palette.accent,
    );
    let text_left = rect.left() + CARD_TEXT_X;
    painter.text(
        egui::pos2(text_left, rect.top() + 19.0),
        Align2::LEFT_CENTER,
        tool.name,
        FontId::new(13.0, semibold_family()),
        palette.text_strong,
    );
    let summary_width = rect.right() - text_left - CARD_PADDING_X;
    let summary = painter.layout(
        tool.summary.to_owned(),
        FontId::proportional(11.5),
        palette.text_weak,
        summary_width,
    );
    let first_line = summary
        .rows
        .first()
        .map_or_else(String::new, |row| row.text());
    let is_cut = summary.rows.len() > 1;
    let summary_text = if is_cut {
        format!("{}\u{2026}", first_line.trim_end())
    } else {
        first_line
    };
    painter.text(
        egui::pos2(text_left, rect.top() + 37.0),
        Align2::LEFT_CENTER,
        summary_text,
        FontId::proportional(11.5),
        palette.text_weak,
    );
    response.on_hover_text(tool.summary)
}
