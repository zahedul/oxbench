use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily};

const INTER: &str = "inter";
const INTER_SEMIBOLD: &str = "inter-semibold";
const JETBRAINS_MONO: &str = "jetbrains-mono";
const PHOSPHOR: &str = "phosphor";
#[cfg(target_os = "macos")]
const SF_PRO: &str = "sf-pro";
#[cfg(target_os = "macos")]
const SF_PRO_SEMIBOLD: &str = "sf-pro-semibold";

/// Headings and emphasis. egui has no font weights, so semibold is its own family.
const SEMIBOLD: &str = "semibold";
/// Phosphor gets its own family: it also maps a-z (for ligatures) and Inter has glyphs in the
/// private-use range, so mixing them in one family shows the wrong glyphs.
const ICONS: &str = "icons";

pub fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

pub fn icon_family() -> FontFamily {
    FontFamily::Name(ICONS.into())
}

pub fn icon_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, icon_family())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    insert_font(
        &mut fonts,
        INTER,
        include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"),
    );
    insert_font(
        &mut fonts,
        INTER_SEMIBOLD,
        include_bytes!("../../../../assets/fonts/Inter-SemiBold.ttf"),
    );
    insert_font(
        &mut fonts,
        JETBRAINS_MONO,
        include_bytes!("../../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    );
    insert_font(
        &mut fonts,
        PHOSPHOR,
        include_bytes!("../../../../assets/fonts/Phosphor.ttf"),
    );

    let mut primaries = PrimaryFonts::bundled();
    if let Some(system) = install_system_fonts(&mut fonts) {
        primaries = primaries.prefer(system);
    }

    // egui's bundled fonts stay at the end of each list as fallbacks for symbols and emoji.
    let proportional_fallbacks = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let monospace_fallbacks = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    fonts.families.insert(
        FontFamily::Proportional,
        with_fallbacks(&primaries.text, &proportional_fallbacks),
    );
    fonts.families.insert(
        FontFamily::Monospace,
        with_fallbacks(&primaries.mono, &monospace_fallbacks),
    );
    fonts.families.insert(
        semibold_family(),
        with_fallbacks(&primaries.semibold, &proportional_fallbacks),
    );
    fonts
        .families
        .insert(icon_family(), vec![PHOSPHOR.to_owned()]);
    ctx.set_fonts(fonts);
}

/// The fonts each family tries first, before egui's own fallbacks.
struct PrimaryFonts {
    text: Vec<String>,
    semibold: Vec<String>,
    mono: Vec<String>,
}

impl PrimaryFonts {
    fn bundled() -> Self {
        Self {
            text: names(&[INTER]),
            semibold: names(&[INTER_SEMIBOLD, INTER]),
            mono: names(&[JETBRAINS_MONO]),
        }
    }

    /// Puts `preferred` ahead of these fonts, which stay behind it for any missing glyph.
    fn prefer(self, preferred: Self) -> Self {
        Self {
            text: [preferred.text, self.text].concat(),
            semibold: [preferred.semibold, self.semibold].concat(),
            mono: [preferred.mono, self.mono].concat(),
        }
    }
}

fn names(fonts: &[&str]) -> Vec<String> {
    fonts.iter().map(|name| (*name).to_owned()).collect()
}

/// On macOS the interface uses the system's own SF Pro, read from the system rather than
/// bundled, so it looks native. Code keeps the bundled `JetBrains` Mono everywhere.
#[cfg(target_os = "macos")]
fn install_system_fonts(fonts: &mut FontDefinitions) -> Option<PrimaryFonts> {
    const SF_PRO_PATH: &str = "/System/Library/Fonts/SFNS.ttf";
    const REGULAR_WEIGHT: f32 = 400.0;
    const SEMIBOLD_WEIGHT: f32 = 600.0;

    let sf_pro = std::fs::read(SF_PRO_PATH).ok()?;
    insert_weighted_font(fonts, SF_PRO, sf_pro.clone(), REGULAR_WEIGHT);
    insert_weighted_font(fonts, SF_PRO_SEMIBOLD, sf_pro, SEMIBOLD_WEIGHT);
    Some(PrimaryFonts {
        text: names(&[SF_PRO]),
        semibold: names(&[SF_PRO_SEMIBOLD]),
        mono: Vec::new(),
    })
}

#[cfg(not(target_os = "macos"))]
fn install_system_fonts(_fonts: &mut FontDefinitions) -> Option<PrimaryFonts> {
    None
}

/// SF Pro is a variable font: one file holds every weight, picked here.
#[cfg(target_os = "macos")]
fn insert_weighted_font(fonts: &mut FontDefinitions, name: &str, bytes: Vec<u8>, weight: f32) {
    let tweak = egui::FontTweak {
        coords: egui::epaint::text::VariationCoords::new([(b"wght", weight)]),
        ..Default::default()
    };
    fonts.font_data.insert(
        name.to_owned(),
        Arc::new(FontData::from_owned(bytes).tweak(tweak)),
    );
}

fn insert_font(fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]) {
    fonts
        .font_data
        .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
}

fn with_fallbacks(primary: &[String], fallbacks: &[String]) -> Vec<String> {
    [primary, fallbacks].concat()
}
