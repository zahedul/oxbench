//! The strip above the content: the current tool's name on the left, search, theme and
//! settings on the right. Its empty space moves the window, as a macOS title bar does.

use eframe::egui::{self, Align2, FontId, Role, Sense, ThemePreference, WidgetInfo};

use super::ShellAction;
use super::settings_menu::{SettingsView, show_settings_button};
use super::theme::{next_theme, theme_icon, theme_label};
use crate::registry::{ToolId, ToolMeta};
use crate::style::fonts::{icon_font, semibold_family};
use crate::style::icons;
use crate::style::palette::Palette;
use crate::style::window::make_window_draggable;
use crate::widgets::icon_button::{show_icon_button, show_toggle_icon_button};
use crate::workspace::Workspace;

pub const TOOLBAR_HEIGHT: f32 = 52.0;
const SEARCH_BUTTON_WIDTH: f32 = 200.0;
const TITLE_TEXT_X: f32 = 30.0;

pub fn show_toolbar(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    theme: ThemePreference,
    palette_shortcut: &str,
    settings_view: &SettingsView<'_>,
    actions: &mut Vec<ShellAction>,
) {
    make_window_draggable(ui, ui.max_rect(), "toolbar");
    let active_tool = workspace.active_tool.map(ToolId::meta);
    ui.horizontal_centered(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            show_settings_button(ui, settings_view, actions);
            if show_icon_button(ui, theme_icon(theme), theme_label(theme)).clicked() {
                actions.push(ShellAction::SetTheme(next_theme(theme)));
            }
            ui.add_space(4.0);
            if show_search_button(ui, palette_shortcut).clicked() {
                actions.push(ShellAction::OpenPalette);
            }
            if let Some(tool) = active_tool {
                show_favorite_button(ui, workspace, tool, actions);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if let Some(tool) = active_tool {
                    show_tool_title(ui, tool);
                }
            });
        });
    });
}

/// Painted rather than laid out, so the two lines stay centred in the bar and are clipped
/// when the window is narrow.
fn show_tool_title(ui: &mut egui::Ui, tool: ToolMeta) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        tool.icon,
        icon_font(19.0),
        palette.accent,
    );
    let text_left = rect.left() + TITLE_TEXT_X;
    painter.text(
        egui::pos2(text_left, rect.center().y + 1.0),
        Align2::LEFT_BOTTOM,
        tool.name,
        FontId::new(14.5, semibold_family()),
        palette.text_strong,
    );
    painter.text(
        egui::pos2(text_left, rect.center().y + 2.0),
        Align2::LEFT_TOP,
        tool.summary,
        FontId::proportional(12.0),
        palette.text_weak,
    );
}

fn show_favorite_button(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    tool: ToolMeta,
    actions: &mut Vec<ShellAction>,
) {
    let is_favorite = workspace.is_favorite(tool.id);
    let label = if is_favorite {
        "Remove from favorites"
    } else {
        "Add to favorites"
    };
    if show_toggle_icon_button(ui, icons::STAR, label, is_favorite).clicked() {
        actions.push(ShellAction::ToggleFavorite(tool.id));
    }
}

fn show_search_button(ui: &mut egui::Ui, shortcut: &str) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(SEARCH_BUTTON_WIDTH, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Search tools"));
    let painter = ui.painter();
    let fill = if response.hovered() {
        palette.surface_hover
    } else {
        palette.surface
    };
    painter.rect_filled(rect, 7, fill);
    painter.text(
        rect.left_center() + egui::vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        icons::MAGNIFYING_GLASS,
        icon_font(14.0),
        palette.text_weak,
    );
    painter.text(
        rect.left_center() + egui::vec2(31.0, 0.0),
        Align2::LEFT_CENTER,
        "Search",
        FontId::proportional(13.5),
        palette.text_weak,
    );
    painter.text(
        rect.right_center() - egui::vec2(10.0, 0.0),
        Align2::RIGHT_CENTER,
        shortcut,
        FontId::proportional(12.0),
        palette.text_weak,
    );
    response
}
