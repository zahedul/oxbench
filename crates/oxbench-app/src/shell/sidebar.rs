use eframe::egui;

use super::{FAVORITE_KEYS, ShellAction};
use crate::registry::{Category, ToolMeta, list_tools_in, search_tools};
use crate::style::icons::{self, icon_text};
use crate::style::palette::{Palette, category_tint};
use crate::style::window::{TITLEBAR_INSET, make_window_draggable};
use crate::widgets::nav_row::{
    NavItem, show_collapsible_section, show_nav_row, show_sidebar_heading,
};
use crate::workspace::{SidebarSection, Workspace};

const FILTER_RADIUS: u8 = 8;
const FILTER_HEIGHT: f32 = 30.0;
/// Room kept at the end of the filter field for its clear button.
const FILTER_CLEAR_WIDTH: f32 = 20.0;

pub fn show_sidebar(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    filter: &mut String,
    actions: &mut Vec<ShellAction>,
) {
    let palette = Palette::of(ui);
    show_titlebar_space(ui);
    show_filter_field(ui, filter);
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if !filter.trim().is_empty() {
                show_filtered_tools(ui, workspace, filter, actions);
                return;
            }
            let home = NavItem {
                icon: icons::HOUSE,
                tint: palette.accent,
                label: "Home",
                is_active: workspace.active_tool.is_none(),
                hint: None,
            };
            if show_nav_row(ui, home).clicked() {
                actions.push(ShellAction::ShowHome);
            }
            show_favorites(ui, workspace, actions);
            for category in Category::ALL {
                show_category(ui, workspace, category, actions);
            }
            ui.add_space(8.0);
        });
}

/// The strip under the traffic-light buttons, which also moves the window when dragged.
fn show_titlebar_space(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TITLEBAR_INSET),
        egui::Sense::hover(),
    );
    make_window_draggable(ui, rect, "sidebar_titlebar");
}

/// A compact, borderless search box in the macOS style. Escape or the clear button empties it.
fn show_filter_field(ui: &mut egui::Ui, filter: &mut String) {
    let palette = Palette::of(ui);
    egui::Frame::default()
        .fill(palette.tile)
        .stroke(egui::Stroke::new(1.0, palette.tile_border))
        .corner_radius(FILTER_RADIUS)
        .inner_margin(egui::Margin::symmetric(8, 0))
        .show(ui, |ui| {
            ui.set_height(FILTER_HEIGHT);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(
                    icon_text(icons::MAGNIFYING_GLASS)
                        .size(13.0)
                        .color(palette.text_weak),
                );
                let has_text = !filter.is_empty();
                let clear_width = if has_text { FILTER_CLEAR_WIDTH } else { 0.0 };
                let field = ui.add(
                    egui::TextEdit::singleline(filter)
                        .frame(egui::Frame::NONE)
                        .hint_text("Search")
                        .font(egui::FontId::proportional(13.0))
                        .align(egui::Align2::LEFT_CENTER)
                        .margin(egui::Margin::ZERO)
                        .desired_width(ui.available_width() - clear_width),
                );
                let should_clear_by_key =
                    field.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape));
                let should_clear_by_click = has_text && show_clear_button(ui).clicked();
                if should_clear_by_key || should_clear_by_click {
                    filter.clear();
                }
            });
        });
}

fn show_clear_button(ui: &mut egui::Ui) -> egui::Response {
    let palette = Palette::of(ui);
    let button =
        egui::Button::new(icon_text(icons::X).size(11.0).color(palette.text_weak)).frame(false);
    let response = ui.add(button);
    // The glyph would otherwise be the button's accessible name.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, "Clear search")
    });
    response.on_hover_text("Clear search")
}

fn show_category(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    category: Category,
    actions: &mut Vec<ShellAction>,
) {
    let section = SidebarSection::Category(category);
    if !show_section(ui, workspace, section, category.label(), actions) {
        return;
    }
    for tool in list_tools_in(category) {
        show_tool_row(ui, workspace, tool, None, actions);
    }
}

fn show_filtered_tools(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    filter: &str,
    actions: &mut Vec<ShellAction>,
) {
    let results = search_tools(filter);
    if results.is_empty() {
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            ui.weak(format!("No tools match \u{201c}{}\u{201d}.", filter.trim()));
        });
        return;
    }
    show_sidebar_heading(ui, "Results");
    for tool in results {
        show_tool_row(ui, workspace, tool, None, actions);
    }
}

fn show_favorites(ui: &mut egui::Ui, workspace: &Workspace, actions: &mut Vec<ShellAction>) {
    if workspace.favorites.is_empty() {
        return;
    }
    if !show_section(
        ui,
        workspace,
        SidebarSection::Favorites,
        "Favorites",
        actions,
    ) {
        return;
    }
    for (id, key) in workspace.favorites.iter().zip(FAVORITE_KEYS) {
        let shortcut = ui
            .ctx()
            .format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key));
        show_tool_row(ui, workspace, id.meta(), Some(&shortcut), actions);
    }
}

/// Shows a foldable section title. Returns whether the section is open.
fn show_section(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    section: SidebarSection,
    title: &str,
    actions: &mut Vec<ShellAction>,
) -> bool {
    let is_collapsed = workspace.is_collapsed(section);
    if show_collapsible_section(ui, title, is_collapsed).clicked() {
        actions.push(ShellAction::ToggleSection(section));
    }
    !is_collapsed
}

fn show_tool_row(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    tool: ToolMeta,
    shortcut: Option<&str>,
    actions: &mut Vec<ShellAction>,
) {
    let item = NavItem {
        icon: tool.icon,
        tint: category_tint(tool.category),
        label: tool.name,
        is_active: workspace.active_tool == Some(tool.id),
        hint: shortcut,
    };
    let response = show_nav_row(ui, item);
    if response.clicked() {
        actions.push(ShellAction::OpenTool(tool.id));
    }
    let is_favorite = workspace.is_favorite(tool.id);
    response.context_menu(|ui| {
        let favorite_label = if is_favorite {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        if ui.button(favorite_label).clicked() {
            actions.push(ShellAction::ToggleFavorite(tool.id));
        }
    });
}
