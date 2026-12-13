use eframe::egui::{self, Align2, Role, Sense, WidgetInfo};

use crate::style::fonts::icon_font;
use crate::style::icons::icon_text;
use crate::style::palette::Palette;

pub const ICON_BUTTON_SIZE: f32 = 28.0;

/// A square, frameless icon button. `label` is the tooltip and the accessible name.
pub fn show_icon_button(ui: &mut egui::Ui, icon: &str, label: &str) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(
        egui::vec2(ICON_BUTTON_SIZE, ICON_BUTTON_SIZE),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    paint_icon_button(ui, &response, icon, false);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

/// An icon button that stays in the accent colour while `is_on`, such as a favorite star.
pub fn show_toggle_icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    is_on: bool,
) -> egui::Response {
    let (_, response) = ui.allocate_exact_size(
        egui::vec2(ICON_BUTTON_SIZE, ICON_BUTTON_SIZE),
        Sense::click(),
    );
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

const SMALL_BUTTON_HEIGHT: f32 = 28.0;
const FRAMED_SIZE: f32 = 40.0;

/// A short framed text button, such as "Copy" beside a value. `caption` is what it shows and
/// `label` its accessible name and tooltip.
pub fn show_small_button(
    ui: &mut egui::Ui,
    caption: &str,
    label: &str,
    is_enabled: bool,
) -> egui::Response {
    let palette = Palette::of(ui);
    let font = crate::style::fonts::text_font(12.0, crate::style::fonts::Weight::Medium);
    let galley = ui
        .painter()
        .layout_no_wrap(caption.to_owned(), font, egui::Color32::PLACEHOLDER);
    let size = egui::vec2(galley.size().x + 20.0, SMALL_BUTTON_HEIGHT);
    let sense = if is_enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, is_enabled, label));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() && is_enabled {
            palette.button_hover
        } else {
            palette.button
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            7,
            fill,
            egui::Stroke::new(1.0, palette.border),
            egui::StrokeKind::Inside,
        );
        let color = if is_enabled {
            palette.text
        } else {
            palette.text_faint
        };
        painter.galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    if !is_enabled {
        return response;
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

/// A 40-point square icon button with a border, for the window's top-right controls.
pub fn show_framed_icon_button(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    is_on: bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(FRAMED_SIZE, FRAMED_SIZE), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_on, label));
    if ui.is_rect_visible(rect) {
        let palette = Palette::of(ui);
        let fill = if response.hovered() {
            palette.button_hover
        } else if palette.is_dark {
            palette.button
        } else {
            egui::Color32::from_white_alpha(179)
        };
        let border = if palette.is_dark {
            palette.border
        } else {
            palette.card_border
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            10,
            fill,
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        let color = if is_on {
            palette.accent_text
        } else {
            palette.text
        };
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            icon_font(18.0),
            color,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

/// The main action of a toolbar: filled with the accent colour.
pub fn primary_button(ui: &egui::Ui, label: &str) -> egui::Button<'static> {
    let palette = Palette::of(ui);
    let text = egui::RichText::new(label)
        .font(crate::style::fonts::text_font(
            13.0,
            crate::style::fonts::Weight::Semibold,
        ))
        .color(palette.on_accent);
    egui::Button::new(text)
        .fill(palette.accent)
        .stroke(egui::Stroke::NONE)
}
