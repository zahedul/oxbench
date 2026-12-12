//! The top of the content area. On the home screen it holds only the window controls; on a
//! tool it shows the tool's tile, name and summary beside them.

use eframe::egui::{self, ThemePreference};

use super::ShellAction;
use super::settings_menu::{SettingsView, show_settings_button};
use super::theme::{next_theme, theme_icon, theme_label};
use crate::registry::{ToolId, ToolMeta};
use crate::style::fonts::{Weight, grotesk_family, mono_font, text_family};
use crate::style::icons;
use crate::style::palette::Palette;
use crate::style::window::make_window_draggable;
use crate::widgets::glyph_tile::{TileSize, TileTone, show_glyph_tile};
use crate::widgets::icon_button::show_framed_icon_button;
use crate::workspace::Workspace;

const CONTROLS_HEIGHT: f32 = 40.0;
const TITLE_GAP: f32 = 14.0;

pub struct HeaderView<'a> {
    pub workspace: &'a Workspace,
    pub theme: ThemePreference,
    pub settings: &'a SettingsView<'a>,
}

pub fn show_page_header(ui: &mut egui::Ui, view: &HeaderView<'_>, actions: &mut Vec<ShellAction>) {
    let tool = view.workspace.active_tool.map(ToolId::meta);
    let height = if tool.is_some() {
        44.0
    } else {
        CONTROLS_HEIGHT
    };
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    make_window_draggable(ui, rect, "page_header");
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 10.0;
    show_settings_button(&mut row, view.settings, actions);
    if show_framed_icon_button(
        &mut row,
        theme_icon(view.theme),
        theme_label(view.theme),
        false,
    )
    .clicked()
    {
        actions.push(ShellAction::SetTheme(next_theme(view.theme)));
    }
    let Some(tool) = tool else {
        return;
    };
    show_favorite_button(&mut row, view.workspace, tool, actions);
    if Palette::of(&row).is_dark {
        show_local_badge(&mut row);
    }
    row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        show_tool_title(ui, tool);
    });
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
    if show_framed_icon_button(ui, icons::STAR, label, is_favorite).clicked() {
        actions.push(ShellAction::ToggleFavorite(tool.id));
    }
}

/// The dark theme's reminder that nothing goes over the network.
fn show_local_badge(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let text = egui::RichText::new("LOCAL \u{b7} 0 NETWORK CALLS")
        .font(mono_font(11.0, Weight::Medium))
        .extra_letter_spacing(1.1)
        .color(palette.success_text);
    egui::Frame::default()
        .fill(palette.success_soft)
        .stroke(egui::Stroke::new(1.0, palette.success.gamma_multiply(0.3)))
        .corner_radius(255)
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.label(text);
        });
}

/// Tile, name and summary, clipped when the window is narrow.
fn show_tool_title(ui: &mut egui::Ui, tool: ToolMeta) {
    let palette = Palette::of(ui);
    ui.spacing_mut().item_spacing.x = TITLE_GAP;
    show_glyph_tile(ui, tool.glyph, TileSize::Large, TileTone::Tinted);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let title = if palette.is_dark {
            egui::RichText::new(tool.name)
                .family(grotesk_family(Weight::Semibold))
                .size(24.0)
        } else {
            egui::RichText::new(tool.name)
                .family(text_family(Weight::Bold))
                .size(22.0)
        };
        ui.add(egui::Label::new(title.color(palette.text_strong)).truncate());
        ui.add(
            egui::Label::new(
                egui::RichText::new(tool.summary)
                    .size(13.5)
                    .color(palette.text_weak),
            )
            .truncate(),
        );
    });
}
