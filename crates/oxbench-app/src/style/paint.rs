//! Shapes egui does not draw on its own: soft radial glows, gradient fills, dashed outlines and
//! round-capped lines. Each is built from plain meshes and line segments.

use std::f32::consts::TAU;

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Shape, Stroke, Vec2};
use eframe::epaint::RoundedRect;
use eframe::epaint::tessellator::path::rounded_rectangle;

const GLOW_SEGMENTS: u32 = 64;

/// An elliptical glow that fades from `color` at `center` to nothing at `radii`, like a CSS
/// `radial-gradient(… color, transparent)`. Nothing for a transparent colour.
pub fn glow_shape(center: Pos2, radii: Vec2, color: Color32) -> Option<Shape> {
    if color == Color32::TRANSPARENT {
        return None;
    }
    // A middle ring eases the falloff, which a straight two-stop fade makes look like a cone.
    let rings = [
        (0.0, color),
        (0.45, color.gamma_multiply(0.55)),
        (1.0, Color32::TRANSPARENT),
    ];
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for &(scale, ring_color) in &rings[1..] {
        for step in 0..GLOW_SEGMENTS {
            let angle = step_angle(step);
            let offset = egui::vec2(angle.cos() * radii.x, angle.sin() * radii.y) * scale;
            mesh.colored_vertex(center + offset, ring_color);
        }
    }
    let inner_ring = 1;
    let outer_ring = 1 + GLOW_SEGMENTS;
    for step in 0..GLOW_SEGMENTS {
        let next = (step + 1) % GLOW_SEGMENTS;
        mesh.add_triangle(0, inner_ring + step, inner_ring + next);
        mesh.add_triangle(inner_ring + step, outer_ring + step, outer_ring + next);
        mesh.add_triangle(inner_ring + step, outer_ring + next, inner_ring + next);
    }
    Some(Shape::mesh(mesh))
}

#[allow(
    clippy::cast_precision_loss,
    reason = "the segment index is at most 64"
)]
fn step_angle(step: u32) -> f32 {
    TAU * step as f32 / GLOW_SEGMENTS as f32
}

/// A rounded rectangle filled with a diagonal gradient, from `start` at the top left to `end`
/// at the bottom right.
pub fn paint_gradient_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    start: Color32,
    end: Color32,
) {
    let outline = rounded_outline(rect, radius);
    let diagonal = rect.size().x + rect.size().y;
    let color_at = |point: Pos2| {
        let along = ((point.x - rect.left()) + (point.y - rect.top())) / diagonal;
        start.lerp_to_gamma(end, along.clamp(0.0, 1.0))
    };
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center()));
    for point in &outline {
        mesh.colored_vertex(*point, color_at(*point));
    }
    let count = u32::try_from(outline.len()).unwrap_or(0);
    for index in 0..count {
        mesh.add_triangle(0, 1 + index, 1 + (index + 1) % count);
    }
    painter.add(Shape::mesh(mesh));
}

/// A dashed outline around a rounded rectangle.
pub fn paint_dashed_rect(painter: &egui::Painter, rect: Rect, radius: f32, stroke: Stroke) {
    const DASH: f32 = 5.0;
    const GAP: f32 = 4.0;
    let mut outline = rounded_outline(rect, radius);
    if let Some(first) = outline.first().copied() {
        outline.push(first);
    }
    painter.extend(Shape::dashed_line(&outline, stroke, DASH, GAP));
}

/// A straight line with round ends, as SVG's `stroke-linecap: round` draws it.
pub fn paint_round_line(painter: &egui::Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    painter.line_segment([from, to], stroke);
    let cap_radius = stroke.width / 2.0;
    painter.circle_filled(from, cap_radius, stroke.color);
    painter.circle_filled(to, cap_radius, stroke.color);
}

fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let mut outline = Vec::new();
    rounded_rectangle(&mut outline, RoundedRect::new(rect, radius));
    outline
}
