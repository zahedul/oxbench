//! The Oxbench mark: a ring over a bar on a rounded tile, drawn at any size.

use eframe::egui::{self, Color32, Pos2, Rect, Shadow, Stroke};

use crate::style::paint::{paint_gradient_rect, paint_round_line};
use crate::style::palette::Palette;

/// The design draws the mark on a 32-unit grid.
const GRID: f32 = 32.0;

/// Paints the mark in `rect`. `has_glow` adds the soft shadow the large hero mark carries.
pub fn paint_logo(painter: &egui::Painter, rect: Rect, palette: &Palette, has_glow: bool) {
    let unit = rect.width() / GRID;
    let at = |x: f32, y: f32| Pos2::new(rect.left() + x * unit, rect.top() + y * unit);
    let radius = 9.0 * unit;
    if palette.is_dark {
        if has_glow {
            paint_glow_shadow(
                painter,
                rect,
                radius,
                Color32::from_rgba_unmultiplied(255, 106, 61, 115),
                [0, 0],
                28,
            );
        }
        painter.rect_filled(rect, radius, Color32::from_rgb(0x12, 0x15, 0x1A));
        painter.rect_stroke(
            rect.shrink(0.5),
            radius,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 106, 61, 140)),
            egui::StrokeKind::Inside,
        );
        let ring = Color32::from_rgb(0xFF, 0x7D, 0x52);
        // A wider, faint ring under the real one stands in for the design's blur filter.
        painter.circle_stroke(
            at(16.0, 13.0),
            6.3 * unit,
            Stroke::new(6.0 * unit, ring.gamma_multiply(0.18)),
        );
        painter.circle_stroke(at(16.0, 13.0), 6.3 * unit, Stroke::new(3.2 * unit, ring));
        let bar = Color32::from_rgba_unmultiplied(255, 255, 255, 199);
        paint_round_line(
            painter,
            at(7.5, 24.6),
            at(24.5, 24.6),
            Stroke::new(2.8 * unit, bar),
        );
    } else {
        if has_glow {
            paint_glow_shadow(
                painter,
                rect,
                radius,
                Color32::from_rgba_unmultiplied(178, 67, 29, 77),
                [0, 10],
                18,
            );
        }
        paint_gradient_rect(
            painter,
            rect,
            radius,
            Color32::from_rgb(0xE2, 0x7B, 0x50),
            Color32::from_rgb(0xB2, 0x43, 0x1D),
        );
        painter.circle_stroke(
            at(16.0, 13.0),
            6.3 * unit,
            Stroke::new(3.2 * unit, Color32::WHITE),
        );
        let bar = Color32::from_rgba_unmultiplied(255, 255, 255, 235);
        paint_round_line(
            painter,
            at(7.5, 24.6),
            at(24.5, 24.6),
            Stroke::new(2.8 * unit, bar),
        );
    }
}

fn paint_glow_shadow(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    offset: [i8; 2],
    blur: u8,
) {
    let shadow = Shadow {
        offset,
        blur,
        spread: 0,
        color,
    };
    painter.add(shadow.as_shape(rect, radius));
}

/// Allocates a square of `size` and paints the mark in it.
pub fn show_logo(ui: &mut egui::Ui, size: f32, has_glow: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_logo(ui.painter(), rect, &Palette::of(ui), has_glow);
    }
    response
}
