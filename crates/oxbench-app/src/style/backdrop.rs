//! The window's backdrop: warm paper with green dots in light, a faint grid with an orange
//! glow in dark.

use eframe::egui::{self, Pos2, Rect, Shape, Stroke};

use super::paint::glow_shape;
use super::palette::Palette;

const DOT_SPACING: f32 = 22.0;
const DOT_RADIUS: f32 = 1.15;
const GRID_SPACING: f32 = 48.0;

/// The canvas colour and its corner glows, behind the whole window.
pub fn paint_canvas(painter: &egui::Painter, window: Rect, palette: &Palette) {
    painter.extend(canvas_shapes(window, palette));
}

/// What `paint_canvas` paints. Cards draw it again under their frost.
pub fn canvas_shapes(window: Rect, palette: &Palette) -> Vec<Shape> {
    let at = |x: f32, y: f32| {
        Pos2::new(
            window.left() + window.width() * x,
            window.top() + window.height() * y,
        )
    };
    let glows = if palette.is_dark {
        vec![
            (
                at(0.88, -0.08),
                egui::vec2(640.0, 420.0) * 0.62,
                palette.glow_primary,
            ),
            (
                at(0.0, 1.12),
                egui::vec2(720.0, 520.0) * 0.62,
                palette.glow_secondary,
            ),
        ]
    } else {
        vec![
            (
                at(0.0, 0.0),
                egui::vec2(800.0, 460.0) * 0.62,
                palette.glow_primary,
            ),
            (
                at(1.0, 0.0),
                egui::vec2(760.0, 480.0) * 0.6,
                palette.glow_secondary,
            ),
            (
                at(0.7, 1.15),
                egui::vec2(800.0, 500.0) * 0.62,
                palette.glow_tertiary,
            ),
        ]
    };
    std::iter::once(Shape::rect_filled(window, 0, palette.canvas))
        .chain(
            glows
                .into_iter()
                .filter_map(|(center, radii, color)| glow_shape(center, radii, color)),
        )
        .collect()
}

/// Dots or grid lines over the content area, kept out from under the sidebar.
pub fn paint_pattern(painter: &egui::Painter, area: Rect, palette: &Palette) {
    if palette.is_dark {
        paint_grid(painter, area, palette);
    } else {
        paint_dots(painter, area, palette);
    }
}

fn paint_dots(painter: &egui::Painter, area: Rect, palette: &Palette) {
    let mut y = area.top() + DOT_SPACING / 2.0;
    while y < area.bottom() {
        let mut x = area.left() + DOT_SPACING / 2.0;
        while x < area.right() {
            painter.circle_filled(Pos2::new(x, y), DOT_RADIUS, palette.canvas_pattern);
            x += DOT_SPACING;
        }
        y += DOT_SPACING;
    }
}

fn paint_grid(painter: &egui::Painter, area: Rect, palette: &Palette) {
    let stroke = Stroke::new(1.0, palette.canvas_pattern);
    let mut x = area.left();
    while x < area.right() {
        painter.vline(x, area.y_range(), stroke);
        x += GRID_SPACING;
    }
    let mut y = area.top();
    while y < area.bottom() {
        painter.hline(area.x_range(), y, stroke);
        y += GRID_SPACING;
    }
}
