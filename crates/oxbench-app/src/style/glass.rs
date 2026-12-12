//! Frosted-glass cards for the light theme. egui has no backdrop blur, so the frost is built
//! from what the backdrop is made of. Blurring the soft layers (the canvas, its corner glows and
//! the waves) leaves them almost unchanged, while the sharp ones (the dot grid and the line
//! drawing) blur away. So under a card the soft layers are drawn again, a little more
//! saturated, which hides the sharp ones, and the translucent card fill goes on top.

use eframe::egui::{self, Color32, Rect, Shape, Stroke, ecolor::Hsva};

use super::backdrop::canvas_shapes;
use super::page_art::wave_shapes;
use super::palette::Palette;

/// Like CSS `saturate(1.2)` in the frosted look.
const BACKDROP_SATURATION: f32 = 1.2;
/// Used when the backdrop isn't known (a tool drawn on its own, as in tests), like the CSS
/// fallback for a webview without `backdrop-filter`.
const FALLBACK_FILL: Color32 = Color32::from_rgba_premultiplied(217, 217, 217, 217);

/// Where the backdrop was painted this frame, so cards can draw their frost to match it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub window: Rect,
    pub content: Rect,
    pub page: usize,
}

impl Backdrop {
    fn id() -> egui::Id {
        egui::Id::unique("oxbench_glass_backdrop")
    }

    /// Call after painting the backdrop and before any card.
    pub fn remember(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(Self::id(), self));
    }

    fn recall(ctx: &egui::Context) -> Option<Self> {
        ctx.data(|data| data.get_temp(Self::id()))
    }
}

/// A card's surface in two layers: the frost, clipped to the card, and the fill and border over
/// it.
pub struct GlassLayers {
    pub frost_clip: Rect,
    pub frost: Shape,
    pub surface: Shape,
}

pub fn glass_layers(
    ctx: &egui::Context,
    painter_clip: Rect,
    rect: Rect,
    radius: f32,
    palette: &Palette,
) -> GlassLayers {
    let border = Shape::rect_stroke(
        rect,
        radius,
        Stroke::new(1.0, palette.card_border),
        egui::StrokeKind::Inside,
    );
    let backdrop = Backdrop::recall(ctx).filter(|_| !palette.is_dark);
    let fill = match (palette.is_dark, backdrop) {
        (true, _) => palette.card,
        (false, Some(_)) => palette.card_glass,
        (false, None) => FALLBACK_FILL,
    };
    let frost = backdrop.map_or(Shape::Noop, |backdrop| {
        let vivid = saturated(palette);
        let mut shapes = canvas_shapes(backdrop.window, &vivid);
        shapes.extend(wave_shapes(backdrop.content, &vivid, backdrop.page));
        Shape::Vec(shapes)
    });
    GlassLayers {
        frost_clip: rect.intersect(painter_clip),
        frost,
        surface: Shape::Vec(vec![Shape::rect_filled(rect, radius, fill), border]),
    }
}

/// Paints the card's surface with `painter`, below anything painted after it.
pub fn paint_glass(painter: &egui::Painter, rect: Rect, radius: f32, palette: &Palette) {
    let layers = glass_layers(painter.ctx(), painter.clip_rect(), rect, radius, palette);
    painter.with_clip_rect(layers.frost_clip).add(layers.frost);
    painter.add(layers.surface);
}

/// The backdrop's soft colours, made a little more vivid as the frost does.
fn saturated(palette: &Palette) -> Palette {
    let mut vivid = *palette;
    for color in [
        &mut vivid.canvas,
        &mut vivid.glow_primary,
        &mut vivid.glow_secondary,
        &mut vivid.glow_tertiary,
        &mut vivid.accent,
    ] {
        *color = saturate(*color, BACKDROP_SATURATION);
    }
    vivid
}

fn saturate(color: Color32, factor: f32) -> Color32 {
    let mut hsva = Hsva::from(color);
    hsva.s = (hsva.s * factor).min(1.0);
    Color32::from(hsva)
}

#[cfg(test)]
mod tests {
    use super::super::palette::LIGHT;
    use super::*;

    fn card() -> Rect {
        Rect::from_min_size(egui::pos2(300.0, 200.0), egui::vec2(400.0, 300.0))
    }

    #[test]
    fn saturating_keeps_greys_and_deepens_colours() {
        let grey = Color32::from_rgb(120, 120, 120);
        assert_eq!(saturate(grey, 1.2), grey);
        let green = Color32::from_rgb(0xCF, 0xE7, 0xDF);
        assert!(saturate(green, 1.2).r() < green.r());
    }

    #[test]
    fn without_a_backdrop_cards_fall_back_to_a_near_solid_fill() {
        let ctx = egui::Context::default();
        let layers = glass_layers(&ctx, Rect::EVERYTHING, card(), 14.0, &LIGHT);
        assert!(matches!(layers.frost, Shape::Noop));
        let Shape::Vec(surface) = layers.surface else {
            panic!("the surface is a fill and a border");
        };
        assert!(matches!(&surface[0], Shape::Rect(fill) if fill.fill == FALLBACK_FILL));
    }

    #[test]
    fn with_a_backdrop_the_frost_is_clipped_to_the_card() {
        let ctx = egui::Context::default();
        let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0));
        Backdrop {
            window,
            content: window,
            page: 0,
        }
        .remember(&ctx);
        let layers = glass_layers(&ctx, window, card(), 14.0, &LIGHT);
        assert_eq!(layers.frost_clip, card());
        assert!(matches!(layers.frost, Shape::Vec(ref shapes) if shapes.len() > 2));
    }
}
