use eframe::egui::{self, Align2, FontId, Role, Sense, WidgetInfo};

use crate::components::glyph_tile::{TileSize, TileTone, paint_glyph_tile};
use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::palette::Palette;

const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: u8 = 8;
const ROW_PADDING_X: f32 = 8.0;
const LABEL_GAP: f32 = 10.0;
const HINT_RIGHT_PAD: f32 = 8.0;
const GROUP_LABEL_HEIGHT: f32 = 27.0;
const GROUP_LABEL_X: f32 = 10.0;
const GROUP_LABEL_BOTTOM_PAD: f32 = 5.0;

/// What a sidebar row shows: a glyph tile, a label, and an optional hint.
#[derive(Clone, Copy)]
pub struct NavItem<'a> {
    pub glyph: &'a str,
    pub label: &'a str,
    pub is_active: bool,
    /// Shown at the right edge on hover, such as a keyboard shortcut.
    pub hint: Option<&'a str>,
}

/// A full-width sidebar row. The selected row is tinted with the accent and its tile turns solid.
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
        palette.accent_soft
    } else if response.hovered() {
        palette.hover_tint
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, ROW_RADIUS, fill);
    let tile_side = TileSize::Small.side();
    let tile = egui::Rect::from_min_size(
        egui::pos2(
            rect.left() + ROW_PADDING_X,
            rect.center().y - tile_side / 2.0,
        ),
        egui::vec2(tile_side, tile_side),
    );
    let tone = if item.is_active {
        TileTone::Solid
    } else {
        TileTone::Quiet
    };
    paint_glyph_tile(painter, tile, item.glyph, TileSize::Small, tone, &palette);
    let (label_color, weight) = if item.is_active {
        (palette.accent_text, Weight::Semibold)
    } else {
        (palette.nav_text, Weight::Medium)
    };
    painter.text(
        egui::pos2(tile.right() + LABEL_GAP, rect.center().y),
        Align2::LEFT_CENTER,
        item.label,
        text_font(13.5, weight),
        label_color,
    );
    if let Some(hint) = item.hint.filter(|_| response.hovered()) {
        painter.text(
            rect.right_center() - egui::vec2(HINT_RIGHT_PAD, 0.0),
            Align2::RIGHT_CENTER,
            hint,
            mono_font(11.0, Weight::Medium),
            palette.text_faint,
        );
    }
    response
}

/// The icon-only sidebar's row: the glyph tile alone, centred, with the name on hover. Its
/// accessible name is the same as the full row's.
pub fn show_nav_icon(ui: &mut egui::Ui, item: NavItem<'_>) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_HEIGHT + 4.0),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, item.is_active, item.label));
    if ui.is_rect_visible(rect) {
        let fill = if item.is_active {
            palette.accent_soft
        } else if response.hovered() {
            palette.hover_tint
        } else {
            egui::Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, ROW_RADIUS, fill);
        let side = TileSize::Small.side();
        let tile = egui::Rect::from_center_size(rect.center(), egui::vec2(side, side));
        let tone = if item.is_active {
            TileTone::Solid
        } else {
            TileTone::Quiet
        };
        paint_glyph_tile(
            ui.painter(),
            tile,
            item.glyph,
            TileSize::Small,
            tone,
            &palette,
        );
    }
    let hover = match item.hint {
        Some(hint) => format!("{}  {hint}", item.label),
        None => item.label.to_owned(),
    };
    response.on_hover_text(hover)
}

/// The icon-only sidebar's stand-in for a group label: a short rule between groups.
pub fn show_group_rule(ui: &mut egui::Ui) {
    let palette = Palette::of(ui);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 13.0), Sense::hover());
    ui.painter().hline(
        rect.shrink2(egui::vec2(10.0, 0.0)).x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, palette.sidebar_border),
    );
}

/// A plain group label, for groups that do not fold.
pub fn show_group_label(ui: &mut egui::Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), GROUP_LABEL_HEIGHT),
        Sense::hover(),
    );
    let palette = Palette::of(ui);
    paint_group_label(ui, rect, title, palette.text_faint);
}

/// A group label that folds its rows away when clicked. A chevron appears on hover or while
/// folded, as in Finder's sidebar.
pub fn show_collapsible_section(
    ui: &mut egui::Ui,
    title: &str,
    is_collapsed: bool,
) -> egui::Response {
    let palette = Palette::of(ui);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), GROUP_LABEL_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, !is_collapsed, title));
    let color = if response.hovered() {
        palette.text_weak
    } else {
        palette.text_faint
    };
    let label_center_y = paint_group_label(ui, rect, title, color);
    if response.hovered() || is_collapsed {
        let chevron = if is_collapsed {
            icons::CARET_RIGHT
        } else {
            icons::CARET_DOWN
        };
        ui.painter_at(rect).text(
            egui::pos2(rect.right() - HINT_RIGHT_PAD, label_center_y),
            Align2::RIGHT_CENTER,
            chevron,
            icon_font(10.0),
            palette.text_faint,
        );
    }
    response
}

/// Light: small uppercase Inter. Dark: spaced-out uppercase monospace. Returns the label's
/// vertical centre.
fn paint_group_label(ui: &egui::Ui, rect: egui::Rect, title: &str, color: egui::Color32) -> f32 {
    let palette = Palette::of(ui);
    let (font, letter_spacing) = group_label_style(&palette);
    let mut job = egui::text::LayoutJob::single_section(
        title.to_uppercase(),
        egui::TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: letter_spacing,
            ..Default::default()
        },
    );
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    // The label sits low in its row, close to the rows it names.
    let top = rect.bottom() - GROUP_LABEL_BOTTOM_PAD - galley.size().y;
    let center_y = top + galley.size().y / 2.0;
    ui.painter_at(rect)
        .galley(egui::pos2(rect.left() + GROUP_LABEL_X, top), galley, color);
    center_y
}

fn group_label_style(palette: &Palette) -> (FontId, f32) {
    if palette.is_dark {
        (mono_font(10.5, Weight::Semibold), 10.5 * 0.14)
    } else {
        (text_font(11.0, Weight::Semibold), 11.0 * 0.06)
    }
}
