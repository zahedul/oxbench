use eframe::egui::{self, Align2, FontId, Role, Sense, WidgetInfo};

use crate::style::fonts::{icon_font, semibold_family};
use crate::style::icons::icon_text;
use crate::style::palette::Palette;

const ROW_HEIGHT: f32 = 28.0;
const ICON_X: f32 = 10.0;
const LABEL_X: f32 = 34.0;
const SECTION_INDENT: f32 = 2.0;

/// A full-width navigation row in the style of a macOS sidebar: icon and label on a rounded,
/// translucent highlight when hovered or selected.
pub fn show_nav_row(ui: &mut egui::Ui, icon: &str, label: &str, is_active: bool) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_active, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let fill = if is_active {
        palette.sidebar_selected
    } else if response.hovered() {
        palette.sidebar_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, 6, fill);
    let (icon_color, label_color) = if is_active {
        (palette.accent, palette.text_strong)
    } else {
        (palette.text_weak, palette.text)
    };
    painter.text(
        rect.left_center() + egui::vec2(ICON_X, 0.0),
        Align2::LEFT_CENTER,
        icon,
        icon_font(15.0),
        icon_color,
    );
    painter.text(
        rect.left_center() + egui::vec2(LABEL_X, 0.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        label_color,
    );
    response
}

/// Small label that starts a group of rows, with an optional leading icon.
pub fn show_section_label(ui: &mut egui::Ui, icon: Option<&str>, text: &str) {
    let palette = Palette::of(ui);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(SECTION_INDENT);
        ui.spacing_mut().item_spacing.x = 5.0;
        if let Some(icon) = icon {
            ui.label(icon_text(icon).size(11.0).color(palette.text_weak));
        }
        ui.label(
            egui::RichText::new(text)
                .family(semibold_family())
                .size(11.5)
                .color(palette.text_weak),
        );
    });
    ui.add_space(2.0);
}
