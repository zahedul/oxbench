//! Line drawings that hint at what each tool does: braces for JSON, a clock for epoch times,
//! a padlock for passwords. They are sketched on a 100-unit square and drawn at any size,
//! faintly behind a page or on a card.

use std::f32::consts::{PI, TAU};

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, StrokeKind};

use crate::panels::registry::ToolId;

/// The design draws every motif on a 100-unit square.
const GRID: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
    Home,
    Tool(ToolId),
}

/// Shapes for `motif` drawn into the square `frame` with `stroke`.
pub fn motif_shapes(motif: Motif, frame: Rect, stroke: Stroke) -> Vec<Shape> {
    let mut sketch = Sketch::new(frame, stroke);
    match motif {
        Motif::Home => sketch_home(&mut sketch),
        Motif::Tool(id) => sketch_tool(&mut sketch, id),
    }
    sketch.shapes
}

fn sketch_tool(sketch: &mut Sketch, id: ToolId) {
    match id {
        ToolId::JsonViewer => sketch_braces(sketch),
        ToolId::EpochConverter => sketch_clock(sketch),
        ToolId::JwtDecoder => sketch_token(sketch),
        ToolId::HashGenerator => sketch_hash(sketch),
        ToolId::PasswordGenerator => sketch_padlock(sketch),
        ToolId::Bcrypt => sketch_rounds(sketch),
        ToolId::KeyPair => sketch_keys(sketch),
        ToolId::Vault => sketch_safe(sketch),
        ToolId::SavedClips => sketch_clipboard(sketch),
        ToolId::IdGenerator => sketch_id_card(sketch),
        ToolId::RandomString => sketch_dice(sketch),
        ToolId::QrGenerator => sketch_qr(sketch),
        ToolId::LoremIpsum => sketch_paragraph(sketch),
        ToolId::TextCompare => sketch_side_by_side(sketch),
        ToolId::MarkdownPreviewer => sketch_markdown_mark(sketch),
        ToolId::CidrCalculator => sketch_network(sketch),
    }
}

/// The Oxbench mark in outline: a ring over a bar, with an echo of the ring.
fn sketch_home(sketch: &mut Sketch) {
    sketch.circle((50.0, 40.0), 22.0);
    sketch.arc((50.0, 40.0), 31.0, 150.0, 390.0);
    sketch.rect((20.0, 72.0), (80.0, 84.0), 6.0);
}

fn sketch_braces(sketch: &mut Sketch) {
    let left = [
        (32.0, 10.0),
        (26.0, 12.0),
        (23.0, 18.0),
        (23.0, 42.0),
        (15.0, 50.0),
        (23.0, 58.0),
        (23.0, 82.0),
        (26.0, 88.0),
        (32.0, 90.0),
    ];
    sketch.line(&left);
    sketch.line(&left.map(|(x, y)| (GRID - x, y)));
    for (indent, y, end) in [
        (38.0, 30.0, 70.0),
        (44.0, 44.0, 64.0),
        (38.0, 58.0, 66.0),
        (44.0, 72.0, 58.0),
    ] {
        sketch.dot((indent, y), 2.0);
        sketch.line(&[(indent + 6.0, y), (end, y)]);
    }
}

fn sketch_clock(sketch: &mut Sketch) {
    let center = (50.0, 50.0);
    sketch.circle(center, 40.0);
    for hour in 0..12_u8 {
        let angle = TAU * f32::from(hour) / 12.0;
        let inner = if hour % 3 == 0 { 29.0 } else { 33.0 };
        sketch.line(&[polar(center, inner, angle), polar(center, 37.0, angle)]);
    }
    sketch.line(&[center, (50.0, 24.0)]);
    sketch.line(&[center, (68.0, 58.0)]);
    sketch.dot(center, 2.5);
}

/// Three parts joined by dots, like `header.payload.signature`, under a seal.
fn sketch_token(sketch: &mut Sketch) {
    for (left, right) in [(6.0, 30.0), (38.0, 62.0), (70.0, 94.0)] {
        sketch.rect((left, 44.0), (right, 64.0), 6.0);
        sketch.line(&[(left + 6.0, 54.0), (right - 6.0, 54.0)]);
    }
    sketch.dot((34.0, 62.0), 2.0);
    sketch.dot((66.0, 62.0), 2.0);
    sketch.circle((50.0, 22.0), 12.0);
    sketch.line(&[(44.0, 22.0), (48.5, 27.0), (57.0, 17.0)]);
}

/// The Markdown mark: an M and a down arrow in a rounded frame.
fn sketch_markdown_mark(sketch: &mut Sketch) {
    sketch.rect((8.0, 24.0), (92.0, 76.0), 10.0);
    sketch.line(&[
        (22.0, 62.0),
        (22.0, 38.0),
        (34.0, 52.0),
        (46.0, 38.0),
        (46.0, 62.0),
    ]);
    sketch.line(&[(70.0, 38.0), (70.0, 61.0)]);
    sketch.line(&[(60.0, 51.0), (70.0, 62.0), (80.0, 51.0)]);
}

fn sketch_hash(sketch: &mut Sketch) {
    sketch.line(&[(40.0, 12.0), (30.0, 88.0)]);
    sketch.line(&[(68.0, 12.0), (58.0, 88.0)]);
    sketch.line(&[(16.0, 36.0), (88.0, 36.0)]);
    sketch.line(&[(12.0, 64.0), (84.0, 64.0)]);
}

fn sketch_padlock(sketch: &mut Sketch) {
    sketch.arc((50.0, 42.0), 18.0, 180.0, 360.0);
    sketch.line(&[(32.0, 42.0), (32.0, 50.0)]);
    sketch.line(&[(68.0, 42.0), (68.0, 50.0)]);
    sketch.rect((22.0, 50.0), (78.0, 90.0), 8.0);
    sketch.circle((50.0, 65.0), 5.0);
    sketch.line(&[(50.0, 70.0), (50.0, 78.0)]);
    for x in [34.0, 44.0, 56.0, 66.0] {
        sketch.dot((x, 12.0), 2.0);
    }
}

/// A safe: a door with a dial and a handle, standing on two feet.
fn sketch_safe(sketch: &mut Sketch) {
    sketch.rect((14.0, 16.0), (86.0, 82.0), 8.0);
    sketch.rect((22.0, 24.0), (78.0, 74.0), 5.0);
    sketch.circle((50.0, 49.0), 13.0);
    sketch.dot((50.0, 49.0), 2.5);
    for (x, y) in [(50.0, 32.0), (50.0, 66.0), (33.0, 49.0), (67.0, 49.0)] {
        sketch.dot((x, y), 1.6);
    }
    sketch.line(&[(70.0, 42.0), (70.0, 56.0)]);
    sketch.line(&[(24.0, 82.0), (24.0, 88.0)]);
    sketch.line(&[(76.0, 82.0), (76.0, 88.0)]);
}

/// Nested diamonds, one per round of key stretching.
fn sketch_rounds(sketch: &mut Sketch) {
    for half in [44.0, 33.0, 22.0, 11.0] {
        sketch.closed(&[
            (50.0, 50.0 - half),
            (50.0 + half, 50.0),
            (50.0, 50.0 + half),
            (50.0 - half, 50.0),
        ]);
    }
    sketch.dot((50.0, 50.0), 2.5);
}

/// Two keys facing each other: a public one and a private one.
fn sketch_keys(sketch: &mut Sketch) {
    sketch_key(sketch, 34.0, 1.0);
    sketch_key(sketch, 68.0, -1.0);
}

/// A key along the row `y`, its head on the left when `direction` is 1 and on the right when -1.
fn sketch_key(sketch: &mut Sketch, y: f32, direction: f32) {
    let x = |offset: f32| 50.0 + direction * (offset - 50.0);
    sketch.circle((x(24.0), y), 13.0);
    sketch.circle((x(24.0), y), 4.0);
    sketch.line(&[(x(37.0), y), (x(88.0), y)]);
    sketch.line(&[(x(76.0), y), (x(76.0), y + 8.0)]);
    sketch.line(&[(x(84.0), y), (x(84.0), y + 6.0)]);
}

fn sketch_clipboard(sketch: &mut Sketch) {
    sketch.rect((22.0, 14.0), (78.0, 92.0), 8.0);
    sketch.rect((38.0, 8.0), (62.0, 20.0), 4.0);
    for (y, end) in [(38.0, 68.0), (50.0, 62.0), (62.0, 66.0), (74.0, 54.0)] {
        sketch.line(&[(32.0, y), (end, y)]);
    }
}

fn sketch_id_card(sketch: &mut Sketch) {
    sketch.rect((8.0, 24.0), (92.0, 76.0), 8.0);
    sketch.circle((28.0, 44.0), 8.0);
    sketch.arc((28.0, 68.0), 12.0, 180.0, 360.0);
    for (y, end) in [(40.0, 82.0), (52.0, 76.0), (64.0, 70.0)] {
        sketch.line(&[(46.0, y), (end, y)]);
    }
}

fn sketch_dice(sketch: &mut Sketch) {
    sketch.rect((10.0, 10.0), (60.0, 60.0), 10.0);
    for pip in [
        (22.0, 22.0),
        (48.0, 22.0),
        (35.0, 35.0),
        (22.0, 48.0),
        (48.0, 48.0),
    ] {
        sketch.dot(pip, 3.5);
    }
    let center = (70.0, 70.0);
    let turn = PI / 9.0;
    let corners = [0.25, 0.75, 1.25, 1.75].map(|quarter| polar(center, 25.0, PI * quarter + turn));
    sketch.closed(&corners);
    sketch.dot(polar(center, 9.0, PI * 1.25 + turn), 3.5);
    sketch.dot(polar(center, 9.0, PI * 0.25 + turn), 3.5);
}

fn sketch_qr(sketch: &mut Sketch) {
    for (left, top) in [(8.0, 8.0), (64.0, 8.0), (8.0, 64.0)] {
        sketch.rect((left, top), (left + 28.0, top + 28.0), 3.0);
        sketch.rect((left + 8.0, top + 8.0), (left + 20.0, top + 20.0), 2.0);
    }
    for (x, y) in [
        (44.0, 10.0),
        (52.0, 22.0),
        (44.0, 34.0),
        (10.0, 44.0),
        (26.0, 48.0),
        (44.0, 48.0),
        (58.0, 44.0),
        (72.0, 48.0),
        (86.0, 44.0),
        (50.0, 62.0),
        (66.0, 66.0),
        (80.0, 62.0),
        (44.0, 78.0),
        (62.0, 84.0),
        (84.0, 80.0),
    ] {
        sketch.rect((x, y), (x + 6.0, y + 6.0), 1.0);
    }
}

fn sketch_paragraph(sketch: &mut Sketch) {
    for (y, end) in [
        (16.0, 90.0),
        (27.0, 84.0),
        (38.0, 88.0),
        (49.0, 60.0),
        (66.0, 90.0),
        (77.0, 86.0),
        (88.0, 52.0),
    ] {
        sketch.line(&[(10.0, y), (end, y)]);
    }
}

fn sketch_side_by_side(sketch: &mut Sketch) {
    for (left, right) in [(6.0, 46.0), (54.0, 94.0)] {
        sketch.rect((left, 12.0), (right, 88.0), 6.0);
        for (y, length) in [(26.0, 24.0), (36.0, 18.0), (58.0, 22.0), (68.0, 14.0)] {
            sketch.line(&[(left + 8.0, y), (left + 8.0 + length, y)]);
        }
        sketch.rect((left + 5.0, 42.0), (right - 5.0, 52.0), 3.0);
    }
}

/// A hub with six linked nodes inside its address range.
fn sketch_network(sketch: &mut Sketch) {
    let center = (50.0, 50.0);
    sketch.circle(center, 7.0);
    sketch.circle(center, 44.0);
    for spoke in 0..6_u8 {
        let angle = TAU * f32::from(spoke) / 6.0 + PI / 6.0;
        let node = polar(center, 32.0, angle);
        sketch.line(&[polar(center, 7.0, angle), polar(center, 27.5, angle)]);
        sketch.circle(node, 4.5);
    }
}

fn polar(center: (f32, f32), radius: f32, angle: f32) -> (f32, f32) {
    (
        center.0 + radius * angle.cos(),
        center.1 + radius * angle.sin(),
    )
}

/// Collects shapes drawn in grid units, placed and scaled into a frame.
struct Sketch {
    frame: Rect,
    stroke: Stroke,
    shapes: Vec<Shape>,
}

impl Sketch {
    fn new(frame: Rect, stroke: Stroke) -> Self {
        Self {
            frame,
            stroke,
            shapes: Vec::new(),
        }
    }

    fn scale(&self) -> f32 {
        self.frame.width() / GRID
    }

    fn at(&self, (x, y): (f32, f32)) -> Pos2 {
        self.frame.min + egui::vec2(x, y) * self.scale()
    }

    fn line(&mut self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.shapes.push(Shape::line(points, self.stroke));
    }

    fn closed(&mut self, points: &[(f32, f32)]) {
        let points = points.iter().map(|point| self.at(*point)).collect();
        self.shapes.push(Shape::closed_line(points, self.stroke));
    }

    fn circle(&mut self, center: (f32, f32), radius: f32) {
        let shape = Shape::circle_stroke(self.at(center), radius * self.scale(), self.stroke);
        self.shapes.push(shape);
    }

    fn dot(&mut self, center: (f32, f32), radius: f32) {
        let color: Color32 = self.stroke.color;
        let shape = Shape::circle_filled(self.at(center), radius * self.scale(), color);
        self.shapes.push(shape);
    }

    fn rect(&mut self, min: (f32, f32), max: (f32, f32), radius: f32) {
        let rect = Rect::from_min_max(self.at(min), self.at(max));
        let shape =
            Shape::rect_stroke(rect, radius * self.scale(), self.stroke, StrokeKind::Middle);
        self.shapes.push(shape);
    }

    /// Part of a circle from `start` to `end`, in degrees clockwise from three o'clock.
    fn arc(&mut self, center: (f32, f32), radius: f32, start: f32, end: f32) {
        const STEPS: u8 = 48;
        let points: Vec<(f32, f32)> = (0..=STEPS)
            .map(|step| {
                let degrees = start + (end - start) * f32::from(step) / f32::from(STEPS);
                polar(center, radius, degrees.to_radians())
            })
            .collect();
        self.line(&points);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_motif() -> impl Iterator<Item = Motif> {
        std::iter::once(Motif::Home).chain(ToolId::ALL.into_iter().map(Motif::Tool))
    }

    #[test]
    fn every_motif_draws_something_inside_its_frame() {
        let frame = Rect::from_min_size(Pos2::new(100.0, 200.0), egui::vec2(300.0, 300.0));
        for motif in every_motif() {
            let shapes = motif_shapes(motif, frame, Stroke::new(1.0, Color32::WHITE));
            assert!(!shapes.is_empty(), "{motif:?}");
            let bounds = shapes
                .iter()
                .map(Shape::visual_bounding_rect)
                .reduce(Rect::union)
                .unwrap();
            assert!(
                frame.expand(2.0).contains_rect(bounds),
                "{motif:?}: {bounds:?}"
            );
        }
    }
}
