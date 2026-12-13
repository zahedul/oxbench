use eframe::egui;

use super::actions::{AppAction, FAVORITE_KEYS};
use crate::APP_NAME;
use crate::backend::update_check::CURRENT_VERSION;
use crate::backend::workspace::{SidebarSection, Workspace};
use crate::components::logo::show_logo;
use crate::components::nav_row::{
    NavItem, show_collapsible_section, show_group_label, show_group_rule, show_nav_icon,
    show_nav_row,
};
use crate::components::pill::paint_dot;
use crate::components::search_button::{show_search_button, show_search_icon_button};
use crate::panels::registry::{Category, ToolMeta, list_tools_in};
use crate::style::fonts::{Weight, grotesk_family, mono_font, text_family};
use crate::style::palette::Palette;
use crate::style::window::{TITLEBAR_INSET, make_window_draggable};

const HOME_GLYPH: &str = "\u{2302}";
const PRIVACY_NOTE: &str = "Offline \u{b7} nothing leaves this device";
const LOGO_SIZE: f32 = 32.0;
/// Room under the traffic-light buttons before the brand row.
const BELOW_TITLEBAR: f32 = 10.0;

/// How much the sidebar shows: names and group labels, or icons only in a narrow window.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SidebarMode {
    Full,
    Compact,
}

pub fn show_sidebar(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    palette_shortcut: &str,
    mode: SidebarMode,
    actions: &mut Vec<AppAction>,
) {
    show_titlebar_space(ui);
    let is_searching = if mode == SidebarMode::Compact {
        show_compact_brand(ui);
        ui.add_space(12.0);
        show_search_icon_button(ui, palette_shortcut).clicked()
    } else {
        show_brand(ui);
        ui.add_space(12.0);
        let search_placeholder = if Palette::of(ui).is_dark {
            "Search"
        } else {
            "Search tools"
        };
        show_search_button(ui, search_placeholder, palette_shortcut).clicked()
    };
    if is_searching {
        actions.push(AppAction::OpenPalette);
    }
    ui.add_space(4.0);
    egui::Panel::bottom("privacy_footer")
        .show_separator_line(false)
        .frame(egui::Frame::default())
        .show(ui, |ui| {
            if mode == SidebarMode::Compact {
                show_compact_privacy_footer(ui);
            } else {
                show_privacy_footer(ui);
            }
        });
    // The bar floats over the sidebar's own right padding, so the rows keep their full width.
    ui.spacing_mut().scroll.floating_allocated_width = 0.0;
    egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if mode == SidebarMode::Full {
                show_group_label(ui, "Workspace");
            }
            let home = NavItem {
                glyph: HOME_GLYPH,
                label: "Home",
                is_active: workspace.active_tool.is_none(),
                hint: None,
            };
            if show_nav_item(ui, home, mode).clicked() {
                actions.push(AppAction::ShowHome);
            }
            show_favorites(ui, workspace, mode, actions);
            for category in Category::ALL {
                show_category(ui, workspace, category, mode, actions);
            }
            ui.add_space(8.0);
        });
}

/// The strip under the traffic-light buttons, which also moves the window when dragged.
fn show_titlebar_space(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TITLEBAR_INSET + BELOW_TITLEBAR),
        egui::Sense::hover(),
    );
    make_window_draggable(ui, rect, "sidebar_titlebar");
}

/// The logo, the name and the version.
fn show_brand(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        show_logo(ui, LOGO_SIZE, false);
        let name = if palette.is_dark {
            egui::RichText::new(APP_NAME)
                .family(grotesk_family(Weight::Bold))
                .size(17.0)
        } else {
            egui::RichText::new(APP_NAME)
                .family(text_family(Weight::Bold))
                .size(16.0)
        };
        ui.label(name.color(palette.text_strong));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            let size = if palette.is_dark { 10.5 } else { 11.0 };
            ui.label(
                egui::RichText::new(format!("v{CURRENT_VERSION}"))
                    .font(mono_font(size, Weight::Medium))
                    .color(palette.text_faint),
            );
        });
    });
}

fn show_nav_item(ui: &mut egui::Ui, item: NavItem<'_>, mode: SidebarMode) -> egui::Response {
    match mode {
        SidebarMode::Full => show_nav_row(ui, item),
        SidebarMode::Compact => show_nav_icon(ui, item),
    }
}

/// The logo alone, centred, for the icon-only sidebar.
fn show_compact_brand(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        show_logo(ui, LOGO_SIZE, false).on_hover_text(format!("{APP_NAME} v{CURRENT_VERSION}"));
    });
}

/// The privacy note's dot alone, with the note on hover.
fn show_compact_privacy_footer(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    ui.add_space(10.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
    paint_dot(
        ui.painter(),
        rect.center(),
        palette.success,
        palette.is_dark,
    );
    response.on_hover_text(PRIVACY_NOTE);
    ui.add_space(12.0);
}

/// A quiet reminder that the tools work on this machine alone.
fn show_privacy_footer(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let (line, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        line.x_range(),
        line.center().y,
        egui::Stroke::new(1.0, palette.sidebar_border),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.x = 8.0;
        let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
        paint_dot(ui.painter(), dot.center(), palette.success, palette.is_dark);
        let text = egui::RichText::new(PRIVACY_NOTE)
            .size(12.5)
            .color(palette.text_weak);
        ui.add(egui::Label::new(text).wrap()).on_hover_text(
            "Every tool runs on this computer. Only the optional update check goes online.",
        );
    });
    ui.add_space(12.0);
}

fn show_category(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    category: Category,
    mode: SidebarMode,
    actions: &mut Vec<AppAction>,
) {
    let section = SidebarSection::Category(category);
    if !show_section(ui, workspace, section, category.label(), mode, actions) {
        return;
    }
    for tool in list_tools_in(category) {
        show_tool_row(ui, workspace, tool, None, mode, actions);
    }
}

fn show_favorites(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    mode: SidebarMode,
    actions: &mut Vec<AppAction>,
) {
    if workspace.favorites.is_empty() {
        return;
    }
    if !show_section(
        ui,
        workspace,
        SidebarSection::Favorites,
        "Favorites",
        mode,
        actions,
    ) {
        return;
    }
    for (id, key) in workspace.favorites.iter().zip(FAVORITE_KEYS) {
        let shortcut = ui
            .ctx()
            .format_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key));
        show_tool_row(ui, workspace, id.meta(), Some(&shortcut), mode, actions);
    }
}

/// Shows a foldable section title. Returns whether the section is open. The icon-only
/// sidebar has no titles to fold by, so it shows a rule and every section open.
fn show_section(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    section: SidebarSection,
    title: &str,
    mode: SidebarMode,
    actions: &mut Vec<AppAction>,
) -> bool {
    if mode == SidebarMode::Compact {
        show_group_rule(ui);
        return true;
    }
    let is_collapsed = workspace.is_collapsed(section);
    if show_collapsible_section(ui, title, is_collapsed).clicked() {
        actions.push(AppAction::ToggleSection(section));
    }
    !is_collapsed
}

fn show_tool_row(
    ui: &mut egui::Ui,
    workspace: &Workspace,
    tool: ToolMeta,
    shortcut: Option<&str>,
    mode: SidebarMode,
    actions: &mut Vec<AppAction>,
) {
    let item = NavItem {
        glyph: tool.glyph,
        label: tool.name,
        is_active: workspace.active_tool == Some(tool.id),
        hint: shortcut,
    };
    let response = show_nav_item(ui, item, mode);
    if response.clicked() {
        actions.push(AppAction::OpenTool(tool.id));
    }
    let is_favorite = workspace.is_favorite(tool.id);
    response.context_menu(|ui| {
        let favorite_label = if is_favorite {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        if ui.button(favorite_label).clicked() {
            actions.push(AppAction::ToggleFavorite(tool.id));
        }
    });
}
