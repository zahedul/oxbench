//! The window's backdrop: warm paper with green dots in light, a faint grid with an orange
//! glow in dark.

use eframe::egui::{self, Pos2, Rect, Stroke};

use super::paint::paint_glow;
use super::palette::Palette;

const DOT_SPACING: f32 = 22.0;
const DOT_RADIUS: f32 = 1.15;
const GRID_SPACING: f32 = 48.0;

/// The canvas colour and its corner glows, behind the whole window.
pub fn paint_canvas(painter: &egui::Painter, window: Rect, palette: &Palette) {
    painter.rect_filled(window, 0, palette.canvas);
    let at = |x: f32, y: f32| {
        Pos2::new(
            window.left() + window.width() * x,
            window.top() + window.height() * y,
        )
    };
    if palette.is_dark {
        paint_glow(
            painter,
            at(0.88, -0.08),
            egui::vec2(640.0, 420.0) * 0.62,
            palette.glow_primary,
        );
        paint_glow(
            painter,
            at(0.0, 1.12),
            egui::vec2(720.0, 520.0) * 0.62,
            palette.glow_secondary,
        );
        paint_orbits(painter, window, palette);
    } else {
        paint_glow(
            painter,
            at(0.0, 0.0),
            egui::vec2(800.0, 460.0) * 0.62,
            palette.glow_primary,
        );
        paint_glow(
            painter,
            at(1.0, 0.0),
            egui::vec2(760.0, 480.0) * 0.6,
            palette.glow_secondary,
        );
        paint_glow(
            painter,
            at(0.7, 1.15),
            egui::vec2(800.0, 500.0) * 0.62,
            palette.glow_tertiary,
        );
    }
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

/// Concentric rings that peek in from the top-right corner.
fn paint_orbits(painter: &egui::Painter, window: Rect, palette: &Palette) {
    let center = Pos2::new(window.right() - 60.0, window.top() + 10.0);
    let ring = |opacity: f32| Stroke::new(1.0, palette.accent.gamma_multiply(opacity));
    painter.circle_stroke(center, 300.0, ring(0.16));
    painter.circle_stroke(center, 160.0, ring(0.14));
    let dotted: Vec<Pos2> = (0..=180_u16)
        .map(|step| {
            let angle = std::f32::consts::TAU * f32::from(step) / 180.0;
            center + egui::vec2(angle.cos(), angle.sin()) * 230.0
        })
        .collect();
    painter.extend(egui::Shape::dashed_line(&dotted, ring(0.2), 2.0, 8.0));
}
