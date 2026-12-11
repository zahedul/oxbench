use eframe::egui::{self, Align2, FontId, Role, Sense, WidgetInfo};

use crate::style::fonts::{icon_font, semibold_family};
use crate::style::icons::{self, icon_text};
use crate::style::palette::Palette;

const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: u8 = 8;
const TILE_SIZE: f32 = 22.0;
const TILE_RADIUS: u8 = 6;
const LARGE_TILE_MIN: f32 = 30.0;
const LARGE_TILE_RADIUS: u8 = 9;
const TILE_X: f32 = 6.0;
const LABEL_X: f32 = 38.0;
const HINT_RIGHT_PAD: f32 = 10.0;
const SECTION_HEIGHT: f32 = 26.0;
const SECTION_INDENT: f32 = 2.0;
const SECTION_GAP: f32 = 10.0;
/// Section titles line up with the row labels below them.
const SECTION_TITLE_X: f32 = 8.0;

/// What a sidebar row shows: a tinted icon on a small tile, a label, and an optional hint.
#[derive(Clone, Copy)]
pub struct NavItem<'a> {
    pub icon: &'a str,
    pub tint: egui::Color32,
    pub label: &'a str,
    pub is_active: bool,
    /// Shown at the right edge on hover, such as a keyboard shortcut.
    pub hint: Option<&'a str>,
}

/// A full-width sidebar row: the selected one is raised on a light card, as in macOS apps.
pub fn show_nav_row(ui: &mut egui::Ui, item: NavItem<'_>) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, item.is_active, item.label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    if item.is_active {
        paint_raised(
            painter,
            rect,
            ROW_RADIUS,
            palette.sidebar_selected,
            &palette,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, ROW_RADIUS, palette.sidebar_hover);
    }
    let tile = egui::Rect::from_min_size(
        egui::pos2(rect.left() + TILE_X, rect.center().y - TILE_SIZE / 2.0),
        egui::vec2(TILE_SIZE, TILE_SIZE),
    );
    paint_icon_tile(painter, tile, item.icon, item.tint, &palette);
    let (label_font, label_color) = if item.is_active {
        (FontId::new(13.5, semibold_family()), palette.text_strong)
    } else {
        (FontId::proportional(13.5), palette.text)
    };
    painter.text(
        rect.left_center() + egui::vec2(LABEL_X, 0.0),
        Align2::LEFT_CENTER,
        item.label,
        label_font,
        label_color,
    );
    if let Some(hint) = item.hint.filter(|_| response.hovered()) {
        painter.text(
            rect.right_center() - egui::vec2(HINT_RIGHT_PAD, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::proportional(12.0),
            palette.text_weak,
        );
    }
    response
}

/// A small rounded square holding a tinted icon. The radius grows with the tile.
pub fn paint_icon_tile(
    painter: &egui::Painter,
    tile: egui::Rect,
    icon: &str,
    tint: egui::Color32,
    palette: &Palette,
) {
    let radius = if tile.width() > LARGE_TILE_MIN {
        LARGE_TILE_RADIUS
    } else {
        TILE_RADIUS
    };
    painter.rect(
        tile,
        radius,
        palette.tile,
        egui::Stroke::new(1.0, palette.tile_border),
        egui::StrokeKind::Inside,
    );
    painter.text(
        tile.center(),
        Align2::CENTER_CENTER,
        icon,
        icon_font(tile.width() * 0.62),
        tint,
    );
}

/// Fills `rect` and lays a soft shadow under it, so it reads as raised.
pub fn paint_raised(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: u8,
    fill: egui::Color32,
    palette: &Palette,
) {
    let shadow = egui::Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: palette.shadow,
    };
    painter.add(shadow.as_shape(rect, radius));
    painter.rect_filled(rect, radius, fill);
}

/// A section title that folds its rows away when clicked. Its chevron appears on hover, as in
/// Finder's sidebar.
pub fn show_collapsible_section(
    ui: &mut egui::Ui,
    title: &str,
    is_collapsed: bool,
) -> egui::Response {
    let palette = Palette::of(ui);
    ui.add_space(8.0);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), SECTION_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, !is_collapsed, title));
    let painter = ui.painter_at(rect);
    let title_color = if response.hovered() {
        palette.text
    } else {
        palette.text_weak
    };
    paint_section_title(ui, rect, title, title_color);
    if response.hovered() || is_collapsed {
        let chevron = if is_collapsed {
            icons::CARET_RIGHT
        } else {
            icons::CARET_DOWN
        };
        painter.text(
            rect.right_center() - egui::vec2(HINT_RIGHT_PAD, 0.0),
            Align2::RIGHT_CENTER,
            chevron,
            icon_font(11.0),
            palette.text_weak,
        );
    }
    response
}

/// A sidebar section title that does nothing when clicked, aligned with the foldable ones.
pub fn show_sidebar_heading(ui: &mut egui::Ui, title: &str) {
    let palette = Palette::of(ui);
    ui.add_space(SECTION_GAP);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), SECTION_HEIGHT),
        Sense::hover(),
    );
    paint_section_title(ui, rect, title, palette.text_weak);
}

fn paint_section_title(ui: &egui::Ui, rect: egui::Rect, title: &str, color: egui::Color32) {
    ui.painter_at(rect).text(
        rect.left_center() + egui::vec2(SECTION_TITLE_X, 0.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        color,
    );
}

/// Small label that starts a group of rows, with an optional leading icon.
pub fn show_section_label(ui: &mut egui::Ui, icon: Option<&str>, text: &str) {
    let palette = Palette::of(ui);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(SECTION_INDENT);
        ui.spacing_mut().item_spacing.x = 5.0;
        if let Some(icon) = icon {
            ui.label(icon_text(icon).size(12.0).color(palette.text_weak));
        }
        ui.label(
            egui::RichText::new(text)
                .size(12.5)
                .color(palette.text_weak),
        );
    });
    ui.add_space(2.0);
}
