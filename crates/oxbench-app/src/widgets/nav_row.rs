use eframe::egui::{self, Align2, FontId, Role, Sense, WidgetInfo};

use crate::style::fonts::{icon_font, semibold_family};
use crate::style::icons::{self, icon_text};
use crate::style::palette::Palette;

const ROW_HEIGHT: f32 = 28.0;
const ROW_RADIUS: u8 = 6;
const ICON_X: f32 = 10.0;
const LABEL_X: f32 = 34.0;
const HINT_RIGHT_PAD: f32 = 8.0;
const SECTION_HEIGHT: f32 = 24.0;
const SECTION_INDENT: f32 = 2.0;
/// Section titles line up with the row icons below them.
const SECTION_TITLE_X: f32 = ICON_X;

/// A full-width navigation row in the style of a macOS sidebar: an accent icon and a label on
/// a rounded, soft highlight when hovered or selected.
pub fn show_nav_row(ui: &mut egui::Ui, icon: &str, label: &str, is_active: bool) -> egui::Response {
    show_nav_row_with_hint(ui, icon, label, is_active, None)
}

/// A navigation row that shows `hint`, such as a keyboard shortcut, at its right edge on hover.
pub fn show_nav_row_with_hint(
    ui: &mut egui::Ui,
    icon: &str,
    label: &str,
    is_active: bool,
    hint: Option<&str>,
) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_active, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter_at(rect);
    let fill = if is_active {
        palette.sidebar_selected
    } else if response.hovered() {
        palette.sidebar_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, ROW_RADIUS, fill);
    let label_color = if is_active {
        palette.text_strong
    } else {
        palette.text
    };
    painter.text(
        rect.left_center() + egui::vec2(ICON_X, 0.0),
        Align2::LEFT_CENTER,
        icon,
        icon_font(15.0),
        palette.accent,
    );
    let label_font = if is_active {
        FontId::new(13.5, semibold_family())
    } else {
        FontId::proportional(13.5)
    };
    painter.text(
        rect.left_center() + egui::vec2(LABEL_X, 0.0),
        Align2::LEFT_CENTER,
        label,
        label_font,
        label_color,
    );
    if let Some(hint) = hint.filter(|_| response.hovered()) {
        painter.text(
            rect.right_center() - egui::vec2(HINT_RIGHT_PAD, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            FontId::proportional(11.5),
            palette.text_weak,
        );
    }
    response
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
    let hover_text = if is_collapsed { "Show" } else { "Hide" };
    response.on_hover_text(format!("{hover_text} {title}"))
}

/// A sidebar section title that does nothing when clicked, aligned with the foldable ones.
pub fn show_sidebar_heading(ui: &mut egui::Ui, title: &str) {
    let palette = Palette::of(ui);
    ui.add_space(8.0);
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
        FontId::new(11.5, semibold_family()),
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
