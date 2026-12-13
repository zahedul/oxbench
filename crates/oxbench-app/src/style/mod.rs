//! Oxbench's look: fonts, icons, colour palette and widget styling, defined once.

pub mod backdrop;
pub mod fonts;
pub mod glass;
pub mod icons;
pub mod layout;
pub mod motifs;
pub mod page_art;
pub mod paint;
pub mod palette;
pub mod theme;
mod visuals;

pub use visuals::paint_edge_fades;
pub mod window;

use eframe::egui;

/// Call once at startup (and in UI tests) before drawing anything.
pub fn install_style(ctx: &egui::Context) {
    fonts::install_fonts(ctx);
    visuals::apply_visuals(ctx);
}
