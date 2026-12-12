use eframe::egui::{self, Shadow};

use crate::components::section_title::show_section_title;
use crate::style::glass::glass_layers;
use crate::style::palette::Palette;

pub const CARD_RADIUS: u8 = 14;
const CARD_PADDING: i8 = 20;

/// The soft shadow under a card.
pub fn card_shadow(palette: &Palette) -> Shadow {
    if palette.is_dark {
        Shadow {
            offset: [0, 10],
            blur: 30,
            spread: 0,
            color: palette.card_shadow,
        }
    } else {
        Shadow {
            offset: [0, 6],
            blur: 16,
            spread: 0,
            color: palette.card_shadow,
        }
    }
}

/// The frame of a card: a rounded glass panel (see `style::glass`) with a thin border and a
/// soft shadow.
pub fn card_frame(palette: &Palette) -> GlassCard {
    GlassCard { palette: *palette }
}

pub struct GlassCard {
    palette: Palette,
}

impl GlassCard {
    pub fn show<R>(
        self,
        ui: &mut egui::Ui,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        // Slots taken before the contents, so the shadow and glass are filled in beneath them.
        let shadow_slot = ui.painter().add(egui::Shape::Noop);
        let frost_slot = ui.painter().add(egui::Shape::Noop);
        let surface_slot = ui.painter().add(egui::Shape::Noop);
        let response = egui::Frame::NONE
            .inner_margin(egui::Margin::same(CARD_PADDING))
            .show(ui, add_contents);
        let rect = response.response.rect;
        let radius = f32::from(CARD_RADIUS);
        ui.painter().set(
            shadow_slot,
            card_shadow(&self.palette).as_shape(rect, radius),
        );
        let layers = glass_layers(ui.ctx(), ui.clip_rect(), rect, radius, &self.palette);
        ui.painter()
            .with_clip_rect(layers.frost_clip)
            .set(frost_slot, layers.frost);
        ui.painter().set(surface_slot, layers.surface);
        response
    }
}

/// A card with a title, grouping one task inside a tool.
pub fn show_card<R>(
    ui: &mut egui::Ui,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let palette = Palette::of(ui);
    card_frame(&palette)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, title);
            ui.add_space(10.0);
            add_contents(ui)
        })
        .inner
}
