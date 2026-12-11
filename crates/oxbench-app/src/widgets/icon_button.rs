use eframe::egui::{self, Align2, Role, Sense, WidgetInfo};

use crate::style::fonts::icon_font;
use crate::style::icons::icon_text;
use crate::style::palette::Palette;

const SIZE: f32 = 28.0;

/// A square, frameless icon button. `label` is the tooltip and the accessible name.
pub fn show_icon_button(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(egui::vec2(SIZE, SIZE), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    paint_icon_button(ui, &response, icon, false);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

/// An icon button that stays highlighted in the accent colour while `is_on`.
pub fn show_toggle_icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    is_on: bool,
) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(egui::vec2(SIZE, SIZE), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_on, label));
    paint_icon_button(ui, &response, icon, is_on);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

fn paint_icon_button(ui: &egui::Ui, response: &egui::Response, icon: &str, is_on: bool) {
    let rect = response.rect;
    if !ui.is_rect_visible(rect) {
        return;
    }
    let palette = Palette::of(ui);
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 6, palette.surface_hover);
    }
    let color = if is_on {
        palette.accent
    } else if response.hovered() {
        palette.text_strong
    } else {
        palette.text_weak
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon,
        icon_font(17.0),
        color,
    );
}

/// A regular framed button with a leading icon.
pub fn icon_label_button(icon: &str, label: &str) -> egui::Button<'static> {
    egui::Button::new((icon_text(icon), label.to_owned()))
}
