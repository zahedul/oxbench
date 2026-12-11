use eframe::egui;

use super::{FAVORITE_KEYS, ShellAction};
use crate::registry::{Category, ToolMeta, list_tools_in};
use crate::style::icons;
use crate::style::palette::Palette;
use crate::style::window::{TITLEBAR_INSET, make_window_draggable};
use crate::widgets::nav_row::{NavItem, show_collapsible_section, show_nav_row};
use crate::workspace::{SidebarSection, Workspace};

pub fn show_sidebar(ui: &mut egui::Ui, workspace: &Workspace, actions: &mut Vec<ShellAction>) {
    show_titlebar_space(ui);
    egui::Panel::bottom("privacy_footer")
        .show_separator_line(false)
        .frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(0, 6)))
        .show(ui, show_privacy_footer);
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let home = NavItem {
                icon: icons::HOUSE,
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

/// A quiet reminder that the tools work on this machine alone.
fn show_privacy_footer(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        let (dot, _) = ui.allocate_exact_size(egui::vec2(6.0, 6.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot.center(), 3.0, palette.success);
        ui.label(
            egui::RichText::new("Local \u{b7} Offline")
                .size(11.5)
                .color(palette.text_weak),
        )
        .on_hover_text(
            "Every tool runs on this computer. Only the optional update check goes online.",
        );
    });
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
