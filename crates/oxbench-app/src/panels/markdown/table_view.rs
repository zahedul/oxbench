//! Markdown tables: a bordered grid whose cells wrap, so every column fits the page.

use crate::backend::markdown::document::{ColumnAlignment, Inline, Table};
use eframe::egui::{self, Sense, Stroke};

use super::inline_text::{InlineGalley, TextLook, layout_inlines, paint_inline_galley};
use crate::style::fonts::Weight;
use crate::style::palette::Palette;

const CELL_PADDING_X: f32 = 14.0;
const CELL_PADDING_Y: f32 = 10.0;
const MIN_COLUMN_WIDTH: f32 = 72.0;
const RADIUS: u8 = 10;

/// Draws `table` across the available width. Returns the link clicked, if any.
#[allow(
    clippy::cast_precision_loss,
    reason = "a table has far fewer columns than f32 can count"
)]
pub fn show_table(ui: &mut egui::Ui, table: &Table, body: TextLook) -> Option<String> {
    let palette = Palette::of(ui);
    let header_look = TextLook {
        weight: Weight::Semibold,
        color: palette.text_strong,
        ..body
    };
    let column_count = table
        .header
        .len()
        .max(table.rows.iter().map(Vec::len).max().unwrap_or(0));
    if column_count == 0 {
        return None;
    }
    let rows: Vec<(&[Vec<Inline>], TextLook)> =
        std::iter::once((table.header.as_slice(), header_look))
            .chain(table.rows.iter().map(|row| (row.as_slice(), body)))
            .collect();
    let natural = natural_column_widths(ui, &rows, column_count);
    let available = ui.available_width() - CELL_PADDING_X * 2.0 * column_count as f32;
    let widths = fit_columns(
        &natural,
        available.max(MIN_COLUMN_WIDTH * column_count as f32),
    );
    let mut clicked = None;
    egui::ScrollArea::horizontal()
        .id_salt(("markdown_table", ui.next_auto_id()))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            clicked = paint_table(ui, &rows, &widths, &table.alignments, &palette);
        });
    clicked
}

#[allow(
    clippy::cast_precision_loss,
    reason = "a table has far fewer columns than f32 can count"
)]
fn natural_column_widths(
    ui: &egui::Ui,
    rows: &[(&[Vec<Inline>], TextLook)],
    column_count: usize,
) -> Vec<f32> {
    let mut widths = vec![0.0_f32; column_count];
    for (cells, look) in rows {
        for (column, cell) in cells.iter().enumerate().take(column_count) {
            let width = layout_inlines(ui, cell, *look, f32::INFINITY)
                .galley
                .size()
                .x;
            widths[column] = widths[column].max(width);
        }
    }
    widths
}

/// Gives narrow columns their natural width and shares what is left among the wide ones, then
/// spreads any spare room so the table spans the page.
#[allow(
    clippy::cast_precision_loss,
    reason = "a table has far fewer columns than f32 can count"
)]
pub fn fit_columns(natural: &[f32], available: f32) -> Vec<f32> {
    let total: f32 = natural.iter().sum();
    if total <= available {
        let spare = (available - total) / natural.len() as f32;
        return natural.iter().map(|width| width + spare).collect();
    }
    let mut widths = vec![0.0; natural.len()];
    let mut order: Vec<usize> = (0..natural.len()).collect();
    order.sort_by(|a, b| natural[*a].total_cmp(&natural[*b]));
    let mut remaining = available;
    for (placed, column) in order.iter().enumerate() {
        let share = remaining / (natural.len() - placed) as f32;
        let width = natural[*column].min(share).max(MIN_COLUMN_WIDTH);
        widths[*column] = width;
        remaining -= width;
    }
    widths
}

fn paint_table(
    ui: &mut egui::Ui,
    rows: &[(&[Vec<Inline>], TextLook)],
    widths: &[f32],
    alignments: &[ColumnAlignment],
    palette: &Palette,
) -> Option<String> {
    let laid_out: Vec<Vec<InlineGalley>> = rows
        .iter()
        .map(|(cells, look)| {
            widths
                .iter()
                .enumerate()
                .map(|(column, width)| {
                    let cell = cells.get(column).map_or(&[][..], Vec::as_slice);
                    layout_inlines(ui, cell, *look, *width)
                })
                .collect()
        })
        .collect();
    let row_heights: Vec<f32> = laid_out
        .iter()
        .map(|cells| {
            cells
                .iter()
                .map(|cell| cell.galley.size().y)
                .fold(0.0, f32::max)
                + CELL_PADDING_Y * 2.0
        })
        .collect();
    let column_lefts: Vec<f32> = widths
        .iter()
        .scan(0.0, |left, width| {
            let this_left = *left;
            *left += width + CELL_PADDING_X * 2.0;
            Some(this_left)
        })
        .collect();
    let table_width: f32 = widths
        .iter()
        .map(|width| width + CELL_PADDING_X * 2.0)
        .sum();
    let table_height: f32 = row_heights.iter().sum();
    let table_id = ui.next_auto_id();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(table_width, table_height), Sense::hover());
    let painter = ui.painter();
    let header_rect = egui::Rect::from_min_size(rect.min, egui::vec2(table_width, row_heights[0]));
    painter.rect_filled(
        header_rect,
        egui::CornerRadius {
            nw: RADIUS,
            ne: RADIUS,
            sw: 0,
            se: 0,
        },
        palette.track,
    );
    let mut clicked = None;
    let mut top = rect.top();
    for (row_index, (cells, height)) in laid_out.iter().zip(&row_heights).enumerate() {
        if row_index > 0 {
            painter.hline(rect.x_range(), top, Stroke::new(1.0, palette.divider));
        }
        for (column, cell) in cells.iter().enumerate() {
            let alignment = alignments.get(column).copied().unwrap_or_default();
            let cell_left = rect.left() + column_lefts[column] + CELL_PADDING_X;
            let slack = widths[column] - cell.galley.size().x;
            let offset = match alignment {
                ColumnAlignment::Left => 0.0,
                ColumnAlignment::Center => slack / 2.0,
                ColumnAlignment::Right => slack,
            };
            let origin = egui::pos2(cell_left + offset, top + CELL_PADDING_Y);
            let cell_rect = egui::Rect::from_min_size(origin, cell.galley.size());
            let response = ui.interact(
                cell_rect,
                table_id.with((row_index, column)),
                Sense::click(),
            );
            if let Some(link) = paint_inline_galley(ui, cell, origin, &response) {
                clicked = Some(link);
            }
        }
        top += height;
    }
    ui.painter().rect_stroke(
        rect,
        RADIUS,
        Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spare_room_is_shared_so_the_table_spans_the_page() {
        assert_eq!(fit_columns(&[100.0, 200.0], 500.0), [200.0, 300.0]);
    }

    #[test]
    fn narrow_columns_keep_their_width_when_space_is_short() {
        let widths = fit_columns(&[80.0, 600.0, 900.0], 700.0);
        assert_eq!(widths[0], 80.0);
        assert!((widths[1] - 310.0).abs() < 0.01, "{widths:?}");
        assert!((widths[2] - 310.0).abs() < 0.01, "{widths:?}");
    }

    #[test]
    fn columns_never_shrink_below_the_minimum() {
        let widths = fit_columns(&[500.0, 500.0, 500.0], 100.0);
        assert!(widths.iter().all(|width| *width >= MIN_COLUMN_WIDTH));
    }
}
