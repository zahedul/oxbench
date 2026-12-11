use eframe::egui;

use crate::style::fonts::semibold_family;
use crate::style::palette::Palette;

/// A softly filled panel with a title, grouping one task inside a tool.
pub fn show_card<R>(
    ui: &mut egui::Ui,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let palette = Palette::of(ui);
    egui::Frame::default()
        .fill(palette.panel)
        .corner_radius(12)
        .inner_margin(egui::Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(title)
                    .family(semibold_family())
                    .size(14.5)
                    .color(palette.text_strong),
            );
            ui.add_space(10.0);
            add_contents(ui)
        })
        .inner
}
