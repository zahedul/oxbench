use eframe::egui::{self, Role, Sense, Shadow, Stroke, WidgetInfo};

use crate::style::fonts::{Weight, text_font};
use crate::style::palette::Palette;

const SEGMENT_HEIGHT: f32 = 30.0;
const SEGMENT_PADDING_X: f32 = 14.0;
const TRACK_PADDING: f32 = 3.0;

/// A segmented control that switches between views of one tool.
pub fn show_view_tabs<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) {
    let palette = Palette::of(ui);
    let galleys: Vec<_> = options
        .iter()
        .map(|(value, label)| {
            let is_selected = *current == *value;
            let weight = if is_selected {
                Weight::Semibold
            } else {
                Weight::Medium
            };
            ui.painter().layout_no_wrap(
                (*label).to_owned(),
                text_font(13.0, weight),
                egui::Color32::PLACEHOLDER,
            )
        })
        .collect();
    let widths: Vec<f32> = galleys
        .iter()
        .map(|galley| galley.size().x + SEGMENT_PADDING_X * 2.0)
        .collect();
    let gap = 2.0;
    let gaps: f32 = widths.iter().skip(1).map(|_| gap).sum();
    let track_size = egui::vec2(
        widths.iter().sum::<f32>() + gaps + TRACK_PADDING * 2.0,
        SEGMENT_HEIGHT + TRACK_PADDING * 2.0,
    );
    let (track, _) = ui.allocate_exact_size(track_size, Sense::hover());
    ui.painter().rect_filled(track, 11, palette.track);
    let mut left = track.left() + TRACK_PADDING;
    for (((value, label), galley), width) in options.iter().zip(galleys).zip(widths) {
        let rect = egui::Rect::from_min_size(
            egui::pos2(left, track.top() + TRACK_PADDING),
            egui::vec2(width, SEGMENT_HEIGHT),
        );
        left += width + gap;
        let is_selected = *current == *value;
        let response = ui.interact(
            rect,
            ui.scope_id().with(("view_tab", *label)),
            Sense::click(),
        );
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, is_selected, *label));
        let painter = ui.painter();
        let color = if is_selected {
            paint_selected_segment(painter, rect, &palette);
            palette.accent_text
        } else {
            if response.hovered() {
                painter.rect_filled(rect, 8, palette.hover_tint);
            }
            palette.text_weak
        };
        painter.galley(rect.center() - galley.size() / 2.0, galley, color);
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            *current = *value;
        }
    }
}

fn paint_selected_segment(painter: &egui::Painter, rect: egui::Rect, palette: &Palette) {
    if palette.is_dark {
        painter.rect(
            rect,
            8,
            palette.accent_soft,
            Stroke::new(1.0, palette.accent_border),
            egui::StrokeKind::Inside,
        );
        return;
    }
    let shadow = Shadow {
        offset: [0, 1],
        blur: 2,
        spread: 0,
        color: egui::Color32::from_black_alpha(30),
    };
    painter.add(shadow.as_shape(rect, 8.0));
    painter.rect_filled(rect, 8, palette.button);
}

const SMALL_TAB_HEIGHT: f32 = 28.0;
const SMALL_TAB_PADDING_X: f32 = 10.0;

/// Compact tabs for a card's title bar: the chosen one is tinted, the rest are plain text.
pub fn show_small_tabs<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    current: &mut T,
    options: &[(T, &str)],
) {
    ui.spacing_mut().item_spacing.x = 4.0;
    for (value, label) in options {
        if show_small_tab(ui, label, *current == *value).clicked() {
            *current = *value;
        }
    }
}

/// One compact tab, or an on/off toggle when used alone.
pub fn show_small_tab(ui: &mut egui::Ui, label: &str, is_selected: bool) -> egui::Response {
    let palette = Palette::of(ui);
    let weight = if is_selected {
        Weight::Semibold
    } else {
        Weight::Medium
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        text_font(12.5, weight),
        egui::Color32::PLACEHOLDER,
    );
    let size = egui::vec2(
        galley.size().x + SMALL_TAB_PADDING_X * 2.0,
        SMALL_TAB_HEIGHT,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, is_selected, label));
    if ui.is_rect_visible(rect) {
        let fill = if is_selected {
            palette.accent_soft
        } else if response.hovered() {
            palette.hover_tint
        } else {
            egui::Color32::TRANSPARENT
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 6, fill);
        if is_selected && palette.is_dark {
            painter.rect_stroke(
                rect,
                6,
                egui::Stroke::new(1.0, palette.accent_border),
                egui::StrokeKind::Inside,
            );
        }
        let color = if is_selected {
            palette.accent_text
        } else {
            palette.text_weak
        };
        painter.galley(rect.center() - galley.size() / 2.0, galley, color);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
