//! Small choice controls: a framed chip that picks one of several, and an on/off switch.

use eframe::egui::{self, Role, Sense, Stroke, WidgetInfo};

use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;

const CHIP_HEIGHT: f32 = 32.0;
const CHIP_PADDING_X: f32 = 12.0;
const SWITCH_SIZE: egui::Vec2 = egui::vec2(36.0, 20.0);
const SWITCH_KNOB_INSET: f32 = 2.0;

/// A monospace chip, such as an algorithm name. The chosen one is outlined in the accent colour.
pub fn show_chip(ui: &mut egui::Ui, label: &str, is_selected: bool) -> egui::Response {
    let palette = Palette::of(ui);
    let weight = if is_selected {
        Weight::Semibold
    } else {
        Weight::Medium
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        mono_font(12.5, weight),
        egui::Color32::PLACEHOLDER,
    );
    let size = egui::vec2(galley.size().x + CHIP_PADDING_X * 2.0, CHIP_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, is_selected, label));
    if ui.is_rect_visible(rect) {
        let (fill, border, color) = if is_selected {
            (palette.accent_soft, palette.accent, palette.accent_text)
        } else if response.hovered() {
            (palette.button_hover, palette.border, palette.text)
        } else {
            (palette.button, palette.border, palette.text)
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            8,
            fill,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        painter.galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A sliding on/off switch with its label to the right. Returns true when it was flipped.
pub fn show_switch(ui: &mut egui::Ui, is_on: &mut bool, label: &str) -> bool {
    let palette = Palette::of(ui);
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        text_font(13.0, Weight::Regular),
        egui::Color32::PLACEHOLDER,
    );
    let gap = 10.0;
    let size = egui::vec2(
        SWITCH_SIZE.x + gap + galley.size().x,
        SWITCH_SIZE.y.max(galley.size().y),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *is_on = !*is_on;
    }
    let is_checked = *is_on;
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, is_checked, label));
    if ui.is_rect_visible(rect) {
        let track = paint_switch_track(ui, rect, response.id, is_checked);
        let text_pos = egui::pos2(track.right() + gap, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_pos, galley, palette.text);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// A switch with no visible label, for rows that title it themselves. Returns true when flipped.
pub fn show_bare_switch(ui: &mut egui::Ui, is_on: &mut bool, accessible_label: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(SWITCH_SIZE, Sense::click());
    if response.clicked() {
        *is_on = !*is_on;
    }
    let is_checked = *is_on;
    response
        .widget_info(|| WidgetInfo::selected(Role::CheckBox, true, is_checked, accessible_label));
    if ui.is_rect_visible(rect) {
        paint_switch_track(ui, rect, response.id, is_checked);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Paints the track and knob at the left of `rect`, sliding between states. Returns the track.
fn paint_switch_track(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    is_checked: bool,
) -> egui::Rect {
    let palette = Palette::of(ui);
    let track = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - SWITCH_SIZE.y / 2.0),
        SWITCH_SIZE,
    );
    let progress = ui.ctx().animate_bool(id, is_checked);
    let track_color = if is_checked {
        palette.accent
    } else {
        palette.border_strong
    };
    let painter = ui.painter();
    painter.rect_filled(track, SWITCH_SIZE.y / 2.0, track_color);
    let radius = SWITCH_SIZE.y / 2.0 - SWITCH_KNOB_INSET;
    let travel = SWITCH_SIZE.x - SWITCH_SIZE.y;
    let knob = egui::pos2(
        track.left() + SWITCH_SIZE.y / 2.0 + travel * progress,
        track.center().y,
    );
    painter.circle_filled(knob, radius, egui::Color32::WHITE);
    track
}
