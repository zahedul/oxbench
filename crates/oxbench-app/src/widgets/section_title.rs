//! Titles for groups of content. Light: a bold sentence-case title. Dark: an uppercase
//! monospace label led by a glowing accent square.

use eframe::egui::{self, Shadow};

use crate::style::fonts::{Weight, mono_family, text_family};
use crate::style::palette::Palette;

const MARKER_SIZE: f32 = 6.0;

/// A card or pane title at its usual size.
pub fn show_section_title(ui: &mut egui::Ui, title: &str) -> egui::Response {
    show_titled_marker(ui, title, 13.0, 11.5)
}

/// A larger title that heads a page section, such as "All tools" on the home screen.
pub fn show_page_section_title(ui: &mut egui::Ui, title: &str) -> egui::Response {
    show_titled_marker(ui, title, 20.0, 12.0)
}

fn show_titled_marker(
    ui: &mut egui::Ui,
    title: &str,
    light_size: f32,
    dark_size: f32,
) -> egui::Response {
    let palette = Palette::of(ui);
    if !palette.is_dark {
        return ui.label(
            egui::RichText::new(title)
                .family(text_family(Weight::Bold))
                .size(light_size)
                .color(palette.text),
        );
    }
    // A short row: `horizontal` would otherwise start at the full control height.
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = dark_size + 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            paint_marker(ui, &palette);
            let text = egui::RichText::new(title.to_uppercase())
                .family(mono_family(Weight::Semibold))
                .size(dark_size)
                .extra_letter_spacing(dark_size * 0.14)
                .color(palette.text);
            show_label_named(ui, text, title)
        })
        .inner
    })
    .inner
}

/// The small glowing square that leads dark-theme titles.
pub fn paint_marker(ui: &mut egui::Ui, palette: &Palette) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(MARKER_SIZE, MARKER_SIZE), egui::Sense::hover());
    let painter = ui.painter();
    let glow = Shadow {
        offset: [0, 0],
        blur: 8,
        spread: 0,
        color: palette.accent.gamma_multiply(0.7),
    };
    painter.add(glow.as_shape(rect, 1.0));
    painter.rect_filled(rect, 1, palette.accent);
}

/// A label that shows `text` but is named `name`, so uppercase styling does not change what
/// screen readers say.
pub fn show_label_named(ui: &mut egui::Ui, text: egui::RichText, name: &str) -> egui::Response {
    let response = ui.label(text);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    response
}

/// The dark theme's monospace caption style, for field labels and small uppercase text.
pub fn caption_text(palette: &Palette, text: &str, size: f32) -> egui::RichText {
    egui::RichText::new(text.to_uppercase())
        .family(mono_family(Weight::Medium))
        .size(size)
        .extra_letter_spacing(size * 0.1)
        .color(palette.text_weak)
}
