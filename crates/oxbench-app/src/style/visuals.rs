use eframe::egui::{self, CornerRadius, FontId, Margin, Shadow, Stroke, TextStyle, Theme, Visuals};

use super::fonts::{Weight, mono_family, text_family};
use super::palette::{DARK, LIGHT, Palette};

const WIDGET_RADIUS: u8 = 9;
const MENU_RADIUS: u8 = 12;

pub fn apply_visuals(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Dark, build_visuals(&DARK, Visuals::dark()));
    ctx.set_visuals_of(Theme::Light, build_visuals(&LIGHT, Visuals::light()));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(12.0, text_family(Weight::Regular)),
            ),
            (
                TextStyle::Body,
                FontId::new(13.5, text_family(Weight::Regular)),
            ),
            (
                TextStyle::Button,
                FontId::new(13.0, text_family(Weight::Medium)),
            ),
            (
                TextStyle::Heading,
                FontId::new(20.0, text_family(Weight::Bold)),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, mono_family(Weight::Regular)),
            ),
        ]
        .into();
        let spacing = &mut style.spacing;
        spacing.item_spacing = egui::vec2(8.0, 8.0);
        // Text fields take their padding from here too, so inputs and buttons line up.
        spacing.button_padding = egui::vec2(16.0, 12.0);
        spacing.interact_size.y = 44.0;
        spacing.menu_margin = Margin::same(8);
        spacing.indent = 18.0;
        spacing.icon_spacing = 7.0;
        spacing.icon_width = 16.0;
        spacing.icon_width_inner = 9.0;
        spacing.scroll = scroll_style();
    });
}

/// A thin rounded bar in its own gutter, so it never sits on top of a card's edge. Like macOS, it
/// shows only while the pointer is over the scrolling area, in the text colour, darker while
/// hovered or dragged.
fn scroll_style() -> egui::style::ScrollStyle {
    egui::style::ScrollStyle {
        floating: true,
        bar_width: 6.0,
        floating_width: 4.0,
        floating_allocated_width: 12.0,
        bar_inner_margin: 4.0,
        bar_outer_margin: 2.0,
        handle_min_length: 24.0,
        foreground_color: true,
        dormant_background_opacity: 0.0,
        active_background_opacity: 0.0,
        interact_background_opacity: 0.0,
        dormant_handle_opacity: 0.0,
        active_handle_opacity: 0.45,
        interact_handle_opacity: 0.7,
        ..egui::style::ScrollStyle::floating()
    }
}

fn build_visuals(palette: &Palette, base: Visuals) -> Visuals {
    let mut visuals = base;
    let radius = CornerRadius::same(WIDGET_RADIUS);

    visuals.panel_fill = palette.canvas;
    visuals.window_fill = palette.background;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = CornerRadius::same(MENU_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(MENU_RADIUS);
    visuals.window_shadow = Shadow {
        offset: [0, 10],
        blur: 30,
        spread: 0,
        color: egui::Color32::from_black_alpha(if palette.is_dark { 140 } else { 36 }),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.extreme_bg_color = palette.surface;
    visuals.text_edit_bg_color = Some(palette.surface);
    visuals.code_bg_color = palette.surface;
    visuals.faint_bg_color = palette.hover_tint;
    visuals.hyperlink_color = palette.accent_text;
    visuals.error_fg_color = palette.error;
    visuals.warn_fg_color = palette.warning;
    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    visuals.collapsing_header_frame = false;
    visuals.indent_has_left_vline = true;
    visuals.striped = false;

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.card;
    widgets.noninteractive.weak_bg_fill = palette.card;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.divider);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.noninteractive.corner_radius = radius;

    widgets.inactive.bg_fill = palette.surface;
    widgets.inactive.weak_bg_fill = palette.button;
    widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text);
    widgets.inactive.corner_radius = radius;

    widgets.hovered.bg_fill = palette.surface_hover;
    widgets.hovered.weak_bg_fill = palette.button_hover;
    widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border_strong);
    widgets.hovered.fg_stroke = Stroke::new(1.5, palette.text_strong);
    widgets.hovered.corner_radius = radius;
    widgets.hovered.expansion = 0.0;

    widgets.active.bg_fill = palette.accent_soft;
    widgets.active.weak_bg_fill = palette.accent_soft;
    widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    widgets.active.fg_stroke = Stroke::new(1.5, palette.accent_text);
    widgets.active.corner_radius = radius;
    widgets.active.expansion = 0.0;

    widgets.open = widgets.hovered;
    visuals
}
