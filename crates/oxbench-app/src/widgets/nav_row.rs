use eframe::egui::{self, Align2, FontId, Role, Sense, WidgetInfo};

use crate::style::fonts::{icon_font, semibold_family};
use crate::style::icons::{self, icon_text};
use crate::style::palette::Palette;

const ROW_HEIGHT: f32 = 26.0;
const ROW_RADIUS: u8 = 5;
const ICON_X: f32 = 8.0;
const LABEL_X: f32 = 30.0;
const HINT_RIGHT_PAD: f32 = 8.0;
const SECTION_HEIGHT: f32 = 22.0;
const SECTION_GAP: f32 = 8.0;
/// Section titles line up with the row icons below them.
const SECTION_TITLE_X: f32 = ICON_X;
const SECTION_INDENT: f32 = 2.0;

/// What a sidebar row shows: an icon, a label, and an optional hint.
#[derive(Clone, Copy)]
pub struct NavItem<'a> {
    pub icon: &'a str,
    pub label: &'a str,
    pub is_active: bool,
    /// Shown at the right edge on hover, such as a keyboard shortcut.
    pub hint: Option<&'a str>,
}

/// A compact, full-width sidebar row with a subtle tint when hovered or selected.
pub fn show_nav_row(ui: &mut egui::Ui, item: NavItem<'_>) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, item.is_active, item.label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let painter = ui.painter();
    let fill = if item.is_active {
        palette.sidebar_selected
    } else if response.hovered() {
        palette.sidebar_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, ROW_RADIUS, fill);
    let (icon_color, label_color) = if item.is_active {
        (palette.accent, palette.text_strong)
    } else {
        (palette.text_weak, palette.text)
    };
    painter.text(
        rect.left_center() + egui::vec2(ICON_X, 0.0),
        Align2::LEFT_CENTER,
        item.icon,
        icon_font(14.0),
        icon_color,
    );
    painter.text(
        rect.left_center() + egui::vec2(LABEL_X, 0.0),
        Align2::LEFT_CENTER,
        item.label,
        FontId::proportional(13.0),
        label_color,
    );
    if let Some(hint) = item.hint.filter(|_| response.hovered()) {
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
    ui.add_space(SECTION_GAP);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), SECTION_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, !is_collapsed, title));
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
        ui.painter_at(rect).text(
            rect.right_center() - egui::vec2(HINT_RIGHT_PAD, 0.0),
            Align2::RIGHT_CENTER,
            chevron,
            icon_font(10.0),
            palette.text_weak,
        );
    }
    response
}

fn paint_section_title(ui: &egui::Ui, rect: egui::Rect, title: &str, color: egui::Color32) {
    ui.painter_at(rect).text(
        rect.left_center() + egui::vec2(SECTION_TITLE_X, 0.0),
        Align2::LEFT_CENTER,
        title,
        FontId::new(11.0, semibold_family()),
        color,
    );
}

/// Small label that starts a group of content, with an optional leading icon.
pub fn show_section_label(ui: &mut egui::Ui, icon: Option<&str>, text: &str) {
    let palette = Palette::of(ui);
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(SECTION_INDENT);
        ui.spacing_mut().item_spacing.x = 5.0;
        if let Some(icon) = icon {
            ui.label(icon_text(icon).size(11.5).color(palette.text_weak));
        }
        ui.label(
            egui::RichText::new(text)
                .family(semibold_family())
                .size(11.5)
                .color(palette.text_weak),
        );
    });
    ui.add_space(4.0);
}
