//! Mermaid ER diagrams drawn as boxes on a grid, joined by labelled lines, without a browser.

use crate::backend::markdown::er_diagram::{Entity, ErDiagram, parse_er_diagram};
use eframe::egui::{self, Color32, Sense, Stroke};

use crate::components::status::{StatusTone, show_status};
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const NAME_SIZE: f32 = 13.5;
const ATTRIBUTE_SIZE: f32 = 12.0;
const LABEL_SIZE: f32 = 12.0;
const BOX_PADDING_X: f32 = 14.0;
const NAME_ROW_HEIGHT: f32 = 38.0;
const ATTRIBUTE_ROW_HEIGHT: f32 = 22.0;
const ATTRIBUTE_GAP: f32 = 14.0;
/// Room between boxes for relationship labels; narrower pages get less, down to the minimum.
const MAX_COLUMN_GAP: f32 = 140.0;
const MIN_COLUMN_GAP: f32 = 56.0;
const ROW_GAP: f32 = 80.0;
const BOX_RADIUS: u8 = 8;
const FRAME_PADDING: i8 = 18;
const MAX_COLUMNS: usize = 4;

/// Draws the diagram in `source`, or explains why it can't.
pub fn show_mermaid_block(ui: &mut egui::Ui, source: &str) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(FRAME_PADDING))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let diagram = parse_er_diagram(source);
            let kind = match &diagram {
                Ok(_) => "MERMAID · ERDIAGRAM",
                Err(_) => "MERMAID",
            };
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(kind)
                        .font(mono_font(11.5, Weight::Semibold))
                        .color(palette.accent_text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("Rendered offline").color(palette.text_weak));
                });
            });
            ui.add_space(14.0);
            match diagram {
                Ok(diagram) if !diagram.entities.is_empty() => {
                    egui::ScrollArea::horizontal()
                        .id_salt(("markdown_er", source.len()))
                        .auto_shrink([false, true])
                        .show(ui, |ui| paint_diagram(ui, &diagram, &palette));
                }
                Ok(_) => show_status(ui, StatusTone::Neutral, "This diagram has no entities."),
                Err(_) => {
                    show_status(
                        ui,
                        StatusTone::Neutral,
                        "Only ER diagrams are drawn. Here is the source:",
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(source.trim_end())
                            .font(mono_font(12.5, Weight::Regular))
                            .color(palette.text),
                    );
                }
            }
        });
}

struct Placed {
    column: usize,
    row: usize,
    size: egui::Vec2,
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a diagram has far fewer boxes, rows and columns than f32 can count"
)]
fn paint_diagram(ui: &mut egui::Ui, diagram: &ErDiagram, palette: &Palette) {
    let sizes: Vec<egui::Vec2> = diagram
        .entities
        .iter()
        .map(|entity| measure_entity(ui, entity))
        .collect();
    let cells = place_on_grid(diagram);
    let placed: Vec<Placed> = cells
        .iter()
        .zip(&sizes)
        .map(|(&(column, row), size)| Placed {
            column,
            row,
            size: *size,
        })
        .collect();
    let column_count = placed.iter().map(|box_| box_.column + 1).max().unwrap_or(1);
    let row_count = placed.iter().map(|box_| box_.row + 1).max().unwrap_or(1);
    let column_widths: Vec<f32> = (0..column_count)
        .map(|column| {
            largest(&placed, |box_| {
                (box_.column == column).then_some(box_.size.x)
            })
        })
        .collect();
    let row_heights: Vec<f32> = (0..row_count)
        .map(|row| largest(&placed, |box_| (box_.row == row).then_some(box_.size.y)))
        .collect();
    let gaps = |count: usize, gap: f32| gap * count.saturating_sub(1) as f32;
    let boxes_width = column_widths.iter().sum::<f32>();
    let column_gap = if column_count > 1 {
        ((ui.available_width() - boxes_width) / (column_count - 1) as f32)
            .clamp(MIN_COLUMN_GAP, MAX_COLUMN_GAP)
    } else {
        0.0
    };
    let content_width = boxes_width + gaps(column_count, column_gap);
    let content_height = row_heights.iter().sum::<f32>() + gaps(row_count, ROW_GAP);
    let width = content_width.max(ui.available_width());
    let (area, _) = ui.allocate_exact_size(egui::vec2(width, content_height), Sense::hover());
    let left = area.left() + (width - content_width) / 2.0;
    let rects: Vec<egui::Rect> = placed
        .iter()
        .map(|box_| {
            let cell_left = left
                + column_widths[..box_.column].iter().sum::<f32>()
                + column_gap * box_.column as f32;
            let cell_top = area.top()
                + row_heights[..box_.row].iter().sum::<f32>()
                + ROW_GAP * box_.row as f32;
            let cell = egui::Rect::from_min_size(
                egui::pos2(cell_left, cell_top),
                egui::vec2(column_widths[box_.column], row_heights[box_.row]),
            );
            egui::Rect::from_center_size(cell.center(), box_.size)
        })
        .collect();
    let painter = ui.painter();
    let line = Stroke::new(1.2, palette.border_strong);
    let mut labels = Vec::new();
    for relationship in &diagram.relationships {
        let (Some(from), Some(to)) = (
            index_of(diagram, &relationship.from),
            index_of(diagram, &relationship.to),
        ) else {
            continue;
        };
        if from == to {
            continue;
        }
        let start = border_point(rects[from], rects[to].center());
        let end = border_point(rects[to], rects[from].center());
        if relationship.is_identifying {
            painter.line_segment([start, end], line);
        } else {
            painter.add(egui::Shape::dashed_line(&[start, end], line, 5.0, 4.0));
        }
        labels.push((start.lerp(end, 0.5), relationship.label.as_str()));
    }
    for (entity, rect) in diagram.entities.iter().zip(&rects) {
        paint_entity(painter, entity, *rect, palette);
    }
    for (center, label) in labels {
        if label.is_empty() || rects.iter().any(|rect| rect.contains(center)) {
            continue;
        }
        let galley = painter.layout_no_wrap(
            label.to_owned(),
            egui::FontId::proportional(LABEL_SIZE),
            palette.text_weak,
        );
        let background = egui::Rect::from_center_size(center, galley.size() + egui::vec2(8.0, 2.0));
        painter.rect_filled(background, 4, palette.card);
        painter.galley(center - galley.size() / 2.0, galley, palette.text_weak);
    }
}

fn largest(placed: &[Placed], size_in: impl Fn(&Placed) -> Option<f32>) -> f32 {
    placed.iter().filter_map(size_in).fold(0.0, f32::max)
}

fn index_of(diagram: &ErDiagram, name: &str) -> Option<usize> {
    diagram
        .entities
        .iter()
        .position(|entity| entity.name == name)
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a diagram has far fewer boxes, rows and columns than f32 can count"
)]
fn measure_entity(ui: &egui::Ui, entity: &Entity) -> egui::Vec2 {
    let painter = ui.painter();
    let name_width = painter
        .layout_no_wrap(
            entity.name.clone(),
            mono_font(NAME_SIZE, Weight::Semibold),
            Color32::PLACEHOLDER,
        )
        .size()
        .x;
    let attribute_width = entity
        .attributes
        .iter()
        .map(|attribute| {
            let text = format!("{} {} {}", attribute.kind, attribute.name, attribute.keys);
            painter
                .layout_no_wrap(
                    text,
                    mono_font(ATTRIBUTE_SIZE, Weight::Regular),
                    Color32::PLACEHOLDER,
                )
                .size()
                .x
                + ATTRIBUTE_GAP * 2.0
        })
        .fold(0.0, f32::max);
    let height = NAME_ROW_HEIGHT + ATTRIBUTE_ROW_HEIGHT * entity.attributes.len() as f32;
    let extra = if entity.attributes.is_empty() {
        0.0
    } else {
        8.0
    };
    egui::vec2(
        name_width.max(attribute_width) + BOX_PADDING_X * 2.0,
        height + extra,
    )
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a diagram has far fewer boxes, rows and columns than f32 can count"
)]
fn paint_entity(painter: &egui::Painter, entity: &Entity, rect: egui::Rect, palette: &Palette) {
    painter.rect(
        rect,
        BOX_RADIUS,
        palette.surface,
        Stroke::new(1.0, palette.border_strong),
        egui::StrokeKind::Inside,
    );
    let name_center = egui::pos2(rect.center().x, rect.top() + NAME_ROW_HEIGHT / 2.0);
    painter.text(
        name_center,
        egui::Align2::CENTER_CENTER,
        &entity.name,
        mono_font(NAME_SIZE, Weight::Semibold),
        palette.text_strong,
    );
    if entity.attributes.is_empty() {
        return;
    }
    painter.hline(
        rect.x_range().shrink(1.0),
        rect.top() + NAME_ROW_HEIGHT,
        Stroke::new(1.0, palette.border),
    );
    let font = mono_font(ATTRIBUTE_SIZE, Weight::Regular);
    for (index, attribute) in entity.attributes.iter().enumerate() {
        let y = rect.top() + NAME_ROW_HEIGHT + 4.0 + ATTRIBUTE_ROW_HEIGHT * (index as f32 + 0.5);
        let left = rect.left() + BOX_PADDING_X;
        let kind = painter.text(
            egui::pos2(left, y),
            egui::Align2::LEFT_CENTER,
            &attribute.kind,
            font.clone(),
            palette.text_weak,
        );
        painter.text(
            egui::pos2(kind.right() + 8.0, y),
            egui::Align2::LEFT_CENTER,
            &attribute.name,
            font.clone(),
            palette.text,
        );
        painter.text(
            egui::pos2(rect.right() - BOX_PADDING_X, y),
            egui::Align2::RIGHT_CENTER,
            &attribute.keys,
            font.clone(),
            palette.accent_text,
        );
    }
}

/// Where the line from `rect`'s centre towards `target` leaves the rectangle.
fn border_point(rect: egui::Rect, target: egui::Pos2) -> egui::Pos2 {
    let center = rect.center();
    let direction = target - center;
    if direction == egui::Vec2::ZERO {
        return center;
    }
    let scale_x = if direction.x == 0.0 {
        f32::INFINITY
    } else {
        rect.width() / 2.0 / direction.x.abs()
    };
    let scale_y = if direction.y == 0.0 {
        f32::INFINITY
    } else {
        rect.height() / 2.0 / direction.y.abs()
    };
    center + direction * scale_x.min(scale_y)
}

/// A (column, row) for each entity. Each one, in the order they appear, takes the free cell
/// closest to the entities it is related to that are already placed, so related boxes sit side
/// by side and lines stay short.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the column count is clamped to 1..=MAX_COLUMNS before the cast"
)]
pub fn place_on_grid(diagram: &ErDiagram) -> Vec<(usize, usize)> {
    let count = diagram.entities.len();
    let columns = (count as f32).sqrt().ceil().clamp(1.0, MAX_COLUMNS as f32) as usize;
    let rows = count.div_ceil(columns);
    let mut cells: Vec<Option<(usize, usize)>> = vec![None; count];
    for entity in 0..count {
        let neighbours: Vec<(usize, usize)> = diagram
            .relationships
            .iter()
            .filter_map(|relationship| {
                let from = index_of(diagram, &relationship.from)?;
                let to = index_of(diagram, &relationship.to)?;
                let other = if from == entity {
                    to
                } else if to == entity {
                    from
                } else {
                    return None;
                };
                cells[other]
            })
            .collect();
        let free = (0..rows)
            .flat_map(|row| (0..columns).map(move |column| (column, row)))
            .filter(|cell| !cells.contains(&Some(*cell)));
        let best = free.min_by_key(|cell| {
            let distance: usize = neighbours
                .iter()
                .map(|other| cell.0.abs_diff(other.0) + cell.1.abs_diff(other.1))
                .sum();
            (distance, cell.1, cell.0)
        });
        cells[entity] = best;
    }
    cells.into_iter().map(Option::unwrap_or_default).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn related_entities_sit_next_to_each_other() {
        let diagram = parse_er_diagram(
            "erDiagram\n users ||--o{ user_roles : holds\n roles ||--o{ user_roles : held\n roles ||--o{ role_permissions : allows\n permissions ||--o{ role_permissions : in\n users ||--o{ user_permissions : given\n permissions ||--o{ user_permissions : to\n",
        )
        .unwrap();
        let cells = place_on_grid(&diagram);
        assert_eq!(cells.len(), 6);
        let mut unique = cells.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 6, "every entity gets its own cell: {cells:?}");
        for relationship in &diagram.relationships {
            let from = cells[index_of(&diagram, &relationship.from).unwrap()];
            let to = cells[index_of(&diagram, &relationship.to).unwrap()];
            let distance = from.0.abs_diff(to.0) + from.1.abs_diff(to.1);
            assert!(
                distance <= 2,
                "{} and {} are {distance} apart",
                relationship.from,
                relationship.to
            );
        }
    }

    #[test]
    fn lines_leave_boxes_at_their_border() {
        let rect = egui::Rect::from_center_size(egui::Pos2::ZERO, egui::vec2(100.0, 40.0));
        let right = border_point(rect, egui::pos2(500.0, 0.0));
        let top = border_point(rect, egui::pos2(0.0, -300.0));
        assert!(right.distance(egui::pos2(50.0, 0.0)) < 0.001, "{right:?}");
        assert!(top.distance(egui::pos2(0.0, -20.0)) < 0.001, "{top:?}");
    }
}
