//! Buttons that look like search fields and open the command palette.

use eframe::egui::{self, Align2, Role, Sense, Shadow, Stroke, WidgetInfo};

use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

/// The sidebar's compact field and the home screen's large one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchButtonSize {
    Compact,
    Large,
}

struct Metrics {
    height: f32,
    radius: u8,
    padding_x: f32,
    icon_size: f32,
    text_gap: f32,
    text_size: f32,
    key_size: f32,
}

impl SearchButtonSize {
    const fn metrics(self) -> Metrics {
        match self {
            SearchButtonSize::Compact => Metrics {
                height: 36.0,
                radius: 8,
                padding_x: 10.0,
                icon_size: 14.0,
                text_gap: 8.0,
                text_size: 13.0,
                key_size: 11.0,
            },
            SearchButtonSize::Large => Metrics {
                height: 48.0,
                radius: 12,
                padding_x: 16.0,
                icon_size: 18.0,
                text_gap: 12.0,
                text_size: 15.0,
                key_size: 12.0,
            },
        }
    }
}

/// A full-width search field look-alike: icon, placeholder and the shortcut as a key cap.
/// Its accessible name is "Search tools".
pub fn show_search_button(
    ui: &mut egui::Ui,
    size: SearchButtonSize,
    placeholder: &str,
    shortcut: &str,
) -> egui::Response {
    let palette = Palette::of(ui);
    let metrics = size.metrics();
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), metrics.height),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Search tools"));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let (fill, border) = field_colors(&palette, size, response.hovered());
    if size == SearchButtonSize::Large && !palette.is_dark {
        let shadow = Shadow {
            offset: [0, 1],
            blur: 2,
            spread: 0,
            color: palette.card_shadow,
        };
        painter.add(shadow.as_shape(rect, metrics.radius));
    }
    painter.rect(
        rect,
        metrics.radius,
        fill,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let icon_center = egui::pos2(
        rect.left() + metrics.padding_x + metrics.icon_size / 2.0,
        rect.center().y,
    );
    painter.text(
        icon_center,
        Align2::CENTER_CENTER,
        icons::MAGNIFYING_GLASS,
        icon_font(metrics.icon_size),
        palette.text_weak,
    );
    let weight = match size {
        SearchButtonSize::Compact => Weight::Medium,
        SearchButtonSize::Large => Weight::Regular,
    };
    painter.text(
        egui::pos2(
            icon_center.x + metrics.icon_size / 2.0 + metrics.text_gap,
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        placeholder,
        text_font(metrics.text_size, weight),
        palette.text_weak,
    );
    let key_right = egui::pos2(rect.right() - metrics.padding_x, rect.center().y);
    paint_key_cap(
        painter,
        key_right,
        shortcut,
        metrics.key_size,
        &palette,
        size,
    );
    response.on_hover_cursor(egui::CursorIcon::Text)
}

fn field_colors(
    palette: &Palette,
    size: SearchButtonSize,
    is_hovered: bool,
) -> (egui::Color32, egui::Color32) {
    if palette.is_dark {
        let fill = if is_hovered {
            palette.button_hover
        } else {
            palette.button
        };
        return (fill, palette.border);
    }
    let fill = match size {
        SearchButtonSize::Compact => palette.background,
        SearchButtonSize::Large => egui::Color32::from_white_alpha(204),
    };
    let border = if is_hovered {
        palette.border_strong
    } else {
        palette.border
    };
    (fill, border)
}

/// A key cap such as ⌘K, right-aligned at `right`.
fn paint_key_cap(
    painter: &egui::Painter,
    right: egui::Pos2,
    text: &str,
    size: f32,
    palette: &Palette,
    field: SearchButtonSize,
) {
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        mono_font(size, Weight::Medium),
        palette.text_weak,
    );
    let padding = match field {
        SearchButtonSize::Compact => egui::vec2(5.0, 1.0),
        SearchButtonSize::Large => egui::vec2(7.0, 3.0),
    };
    let cap = egui::Rect::from_min_max(
        egui::pos2(
            right.x - galley.size().x - padding.x * 2.0,
            right.y - galley.size().y / 2.0 - padding.y,
        ),
        egui::pos2(right.x, right.y + galley.size().y / 2.0 + padding.y),
    );
    let fill = if field == SearchButtonSize::Large && !palette.is_dark {
        palette.background
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect(
        cap,
        4,
        fill,
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(cap.min + padding, galley, palette.text_weak);
}
