use eframe::egui;

use crate::components::copy_button::show_copy_text_button;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const ROW_HEIGHT: f32 = 52.0;
const VALUE_FONT_SIZE: f32 = 15.0;

/// One value per row with its own Copy button, named "`copy_label` N" for screen readers.
/// Only the rows in view are laid out; past `max_height` the list scrolls.
pub fn show_copy_rows(
    ui: &mut egui::Ui,
    id_salt: &str,
    values: &[String],
    copy_label: &str,
    max_height: f32,
) {
    let palette = Palette::of(ui);
    // `show_rows` adds this spacing to every row's height, and the rows sit flush.
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .max_height(max_height)
        .auto_shrink([false, true])
        .show_rows(ui, ROW_HEIGHT, values.len(), |ui, range| {
            for (index, value) in values
                .iter()
                .enumerate()
                .skip(range.start)
                .take(range.len())
            {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), ROW_HEIGHT),
                    egui::Sense::hover(),
                );
                ui.painter().hline(
                    rect.x_range(),
                    rect.top(),
                    egui::Stroke::new(1.0, palette.divider),
                );
                let mut row = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt((id_salt, index))
                        .max_rect(rect)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                show_copy_text_button(&mut row, &format!("{copy_label} {}", index + 1), value);
                row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(value)
                                .font(mono_font(VALUE_FONT_SIZE, Weight::Medium))
                                .color(palette.text),
                        )
                        .truncate(),
                    );
                });
            }
        });
}
