//! The sidebar's search field look-alike, which opens the command palette.

use eframe::egui::{self, Align2, Role, Sense, Stroke, WidgetInfo};

use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const HEIGHT: f32 = 36.0;
const RADIUS: u8 = 8;
const PADDING_X: f32 = 10.0;
const ICON_SIZE: f32 = 14.0;
const TEXT_GAP: f32 = 8.0;
const TEXT_SIZE: f32 = 13.0;
const KEY_SIZE: f32 = 11.0;
const KEY_PADDING: egui::Vec2 = egui::vec2(5.0, 1.0);

/// The icon-only sidebar's search: a square button with the magnifier, under the same
/// accessible name as the full field.
pub fn show_search_icon_button(ui: &mut egui::Ui, shortcut: &str) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Search tools"));
    if ui.is_rect_visible(rect) {
        let (fill, border) = field_colors(&palette, response.hovered());
        ui.painter().rect(
            rect,
            RADIUS,
            fill,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icons::MAGNIFYING_GLASS,
            icon_font(ICON_SIZE),
            palette.text_weak,
        );
    }
    response.on_hover_text(format!("Search tools  {shortcut}"))
}

/// A full-width search field look-alike: icon, placeholder and the shortcut as a key cap.
/// Its accessible name is "Search tools".
pub fn show_search_button(ui: &mut egui::Ui, placeholder: &str, shortcut: &str) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Search tools"));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let (fill, border) = field_colors(&palette, response.hovered());
    painter.rect(
        rect,
        RADIUS,
        fill,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let icon_center = egui::pos2(rect.left() + PADDING_X + ICON_SIZE / 2.0, rect.center().y);
    painter.text(
        icon_center,
        Align2::CENTER_CENTER,
        icons::MAGNIFYING_GLASS,
        icon_font(ICON_SIZE),
        palette.text_weak,
    );
    painter.text(
        egui::pos2(icon_center.x + ICON_SIZE / 2.0 + TEXT_GAP, rect.center().y),
        Align2::LEFT_CENTER,
        placeholder,
        text_font(TEXT_SIZE, Weight::Medium),
        palette.text_weak,
    );
    let key_right = egui::pos2(rect.right() - PADDING_X, rect.center().y);
    paint_key_cap(painter, key_right, shortcut, &palette);
    response.on_hover_cursor(egui::CursorIcon::Text)
}

fn field_colors(palette: &Palette, is_hovered: bool) -> (egui::Color32, egui::Color32) {
    if palette.is_dark {
        let fill = if is_hovered {
            palette.button_hover
        } else {
            palette.button
        };
        return (fill, palette.border);
    }
    let border = if is_hovered {
        palette.border_strong
    } else {
        palette.border
    };
    (palette.background, border)
}

/// A key cap such as ⌘K, right-aligned at `right`.
fn paint_key_cap(painter: &egui::Painter, right: egui::Pos2, text: &str, palette: &Palette) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        mono_font(KEY_SIZE, Weight::Medium),
        palette.text_weak,
    );
    let cap = egui::Rect::from_min_max(
        egui::pos2(
            right.x - galley.size().x - KEY_PADDING.x * 2.0,
            right.y - galley.size().y / 2.0 - KEY_PADDING.y,
        ),
        egui::pos2(right.x, right.y + galley.size().y / 2.0 + KEY_PADDING.y),
    );
    painter.rect(
        cap,
        4,
        egui::Color32::TRANSPARENT,
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(cap.min + KEY_PADDING, galley, palette.text_weak);
}
