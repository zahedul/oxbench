use std::ops::RangeInclusive;

use eframe::egui;

use crate::components::form::show_row_label;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const HEIGHT: f32 = 22.0;
const RAIL_HEIGHT: f32 = 4.0;
const KNOB_RADIUS: f32 = 9.0;

/// The label with `value_text` on the right, and a track slider as wide as the space below.
pub fn show_labelled_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut usize,
    range: RangeInclusive<usize>,
    value_text: &str,
) -> egui::Response {
    let palette = Palette::of(ui);
    ui.horizontal(|ui| {
        show_row_label(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value_text)
                    .font(mono_font(14.0, Weight::Semibold))
                    .color(palette.text),
            );
        });
    });
    show_track_slider(ui, value, range, label)
}

/// A slider as wide as the space it is given: an accent fill up to a round knob. It can be
/// dragged, clicked, or moved with the arrow keys once focused.
pub fn show_track_slider(
    ui: &mut egui::Ui,
    value: &mut usize,
    range: RangeInclusive<usize>,
    label: &str,
) -> egui::Response {
    let palette = Palette::of(ui);
    let (min, max) = (*range.start(), *range.end());
    let (rect, mut response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let rail = rect.shrink2(egui::vec2(KNOB_RADIUS, 0.0));
    let before = *value;
    if let Some(pointer) = response.interact_pointer_pos() {
        let fraction = f64::from(((pointer.x - rail.left()) / rail.width()).clamp(0.0, 1.0));
        *value = value_at(fraction, min, max);
    }
    if response.has_focus() {
        let step = ui.input(|input| {
            i64::from(input.key_pressed(egui::Key::ArrowRight))
                - i64::from(input.key_pressed(egui::Key::ArrowLeft))
        });
        if step > 0 {
            *value = (*value + 1).min(max);
        } else if step < 0 {
            *value = value.saturating_sub(1).max(min);
        }
    }
    *value = (*value).clamp(min, max);
    if *value != before {
        response.mark_changed();
    }
    let current = *value;
    response.widget_info(|| egui::WidgetInfo::slider(true, to_f64(current), label));

    let fraction = fraction_of(current, min, max);
    let knob_x = rail.left() + rail.width() * fraction;
    let center_y = rect.center().y;
    let painter = ui.painter();
    let track = egui::Rect::from_x_y_ranges(
        rail.x_range(),
        center_y - RAIL_HEIGHT / 2.0..=center_y + RAIL_HEIGHT / 2.0,
    );
    painter.rect_filled(track, 2, palette.track);
    let filled = egui::Rect::from_x_y_ranges(rail.left()..=knob_x, track.y_range());
    painter.rect_filled(filled, 2, palette.accent);
    let knob = egui::pos2(knob_x, center_y);
    let ring = if response.hovered() || response.dragged() || response.has_focus() {
        3.0
    } else {
        2.0
    };
    painter.circle(
        knob,
        KNOB_RADIUS,
        palette.card,
        egui::Stroke::new(ring, palette.accent),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn fraction_of(value: usize, min: usize, max: usize) -> f32 {
    if max <= min {
        return 0.0;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a fraction between 0 and 1"
    )]
    let fraction = (to_f64(value - min) / to_f64(max - min)) as f32;
    fraction
}

fn value_at(fraction: f64, min: usize, max: usize) -> usize {
    let offset = (fraction * to_f64(max - min)).round();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "offset is rounded and between 0 and max - min"
    )]
    let offset = offset as usize;
    min + offset
}

fn to_f64(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::{fraction_of, value_at};

    #[test]
    fn maps_between_values_and_positions() {
        assert_eq!(value_at(0.0, 8, 128), 8);
        assert_eq!(value_at(1.0, 8, 128), 128);
        assert_eq!(value_at(0.5, 0, 10), 5);
        assert!((fraction_of(68, 8, 128) - 0.5).abs() < f32::EPSILON);
        assert!(fraction_of(3, 3, 3).abs() < f32::EPSILON);
    }
}
