//! Inter for the interface, Space Grotesk for the dark theme's display type, `JetBrains` Mono for
//! code, glyph tiles and labels, and Phosphor for icons. The three text fonts are variable fonts:
//! one file holds every weight, and each weight in use becomes its own egui family.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};

const INTER_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/Inter.ttf");
const SPACE_GROTESK_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/SpaceGrotesk.ttf");
const JETBRAINS_MONO_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMono.ttf");
const PHOSPHOR_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/Phosphor.ttf");

/// Phosphor gets its own family: it also maps a-z (for ligatures) and Inter has glyphs in the
/// private-use range, so mixing them in one family shows the wrong glyphs.
const ICONS: &str = "icons";
const PHOSPHOR: &str = "phosphor";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
    ExtraBold,
}

impl Weight {
    const ALL: [Weight; 5] = [
        Weight::Regular,
        Weight::Medium,
        Weight::Semibold,
        Weight::Bold,
        Weight::ExtraBold,
    ];

    const fn value(self) -> f32 {
        match self {
            Weight::Regular => 400.0,
            Weight::Medium => 500.0,
            Weight::Semibold => 600.0,
            Weight::Bold => 700.0,
            Weight::ExtraBold => 800.0,
        }
    }

    const fn suffix(self) -> &'static str {
        match self {
            Weight::Regular => "regular",
            Weight::Medium => "medium",
            Weight::Semibold => "semibold",
            Weight::Bold => "bold",
            Weight::ExtraBold => "extrabold",
        }
    }
}

/// The three typefaces of the design.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Face {
    Inter,
    SpaceGrotesk,
    JetBrainsMono,
}

impl Face {
    const ALL: [Face; 3] = [Face::Inter, Face::SpaceGrotesk, Face::JetBrainsMono];

    const fn prefix(self) -> &'static str {
        match self {
            Face::Inter => "inter",
            Face::SpaceGrotesk => "space-grotesk",
            Face::JetBrainsMono => "jetbrains-mono",
        }
    }

    const fn bytes(self) -> &'static [u8] {
        match self {
            Face::Inter => INTER_BYTES,
            Face::SpaceGrotesk => SPACE_GROTESK_BYTES,
            Face::JetBrainsMono => JETBRAINS_MONO_BYTES,
        }
    }

    fn family(self, weight: Weight) -> FontFamily {
        match (self, weight) {
            (Face::Inter, Weight::Regular) => FontFamily::Proportional,
            (Face::JetBrainsMono, Weight::Regular) => FontFamily::Monospace,
            _ => FontFamily::Name(font_name(self, weight).into()),
        }
    }
}

fn font_name(face: Face, weight: Weight) -> String {
    format!("{}-{}", face.prefix(), weight.suffix())
}

/// Inter at `weight`.
pub fn text_family(weight: Weight) -> FontFamily {
    Face::Inter.family(weight)
}

/// `JetBrains` Mono at `weight`.
pub fn mono_family(weight: Weight) -> FontFamily {
    Face::JetBrainsMono.family(weight)
}

/// Space Grotesk at `weight`, the dark theme's display face.
pub fn grotesk_family(weight: Weight) -> FontFamily {
    Face::SpaceGrotesk.family(weight)
}

pub fn text_font(size: f32, weight: Weight) -> FontId {
    FontId::new(size, text_family(weight))
}

pub fn mono_font(size: f32, weight: Weight) -> FontId {
    FontId::new(size, mono_family(weight))
}

pub fn semibold_family() -> FontFamily {
    text_family(Weight::Semibold)
}

pub fn icon_family() -> FontFamily {
    FontFamily::Name(ICONS.into())
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, icon_family())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // egui's bundled fonts stay at the end of each list as fallbacks for symbols and emoji.
    let fallbacks = egui_fallback_fonts(&fonts);
    for face in Face::ALL {
        for weight in Weight::ALL {
            let name = font_name(face, weight);
            insert_weighted_font(&mut fonts, &name, face.bytes(), weight);
            // Inter backs up the other faces: it has symbols they lack, such as ✓ and ✗.
            let inter = font_name(Face::Inter, weight);
            let backup = if face == Face::Inter {
                vec![]
            } else {
                vec![inter]
            };
            fonts.families.insert(
                face.family(weight),
                [vec![name], backup, fallbacks.clone()].concat(),
            );
        }
    }
    fonts.font_data.insert(
        PHOSPHOR.to_owned(),
        Arc::new(FontData::from_static(PHOSPHOR_BYTES)),
    );
    fonts
        .families
        .insert(icon_family(), vec![PHOSPHOR.to_owned()]);
    ctx.set_fonts(fonts);
}

/// Every font egui ships for its two families, in order and without repeats. Its own
/// monospace face is left out, so code never falls back to a second monospace design.
fn egui_fallback_fonts(fonts: &FontDefinitions) -> Vec<String> {
    const EGUI_MONOSPACE: &str = "Hack";
    let mut names: Vec<String> = Vec::new();
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        for name in fonts.families.get(&family).into_iter().flatten() {
            if name != EGUI_MONOSPACE && !names.contains(name) {
                names.push(name.clone());
            }
        }
    }
    names
}

fn insert_weighted_font(
    fonts: &mut FontDefinitions,
    name: &str,
    bytes: &'static [u8],
    weight: Weight,
) {
    let tweak = egui::FontTweak {
        coords: egui::epaint::text::VariationCoords::new([(b"wght", weight.value())]),
        ..Default::default()
    };
    fonts.font_data.insert(
        name.to_owned(),
        Arc::new(FontData::from_static(bytes).tweak(tweak)),
    );
}
