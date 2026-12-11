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
#[cfg(target_os = "macos")]
const SF_MONO: &str = "sf-mono";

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

    let primaries = install_system_fonts(&mut fonts).unwrap_or(BUNDLED_PRIMARIES);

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
        with_fallbacks(primaries.text, &proportional_fallbacks),
    );
    fonts.families.insert(
        FontFamily::Monospace,
        with_fallbacks(primaries.mono, &monospace_fallbacks),
    );
    fonts.families.insert(
        semibold_family(),
        with_fallbacks(primaries.semibold, &proportional_fallbacks),
    );
    fonts
        .families
        .insert(icon_family(), vec![PHOSPHOR.to_owned()]);
    ctx.set_fonts(fonts);
}

/// The fonts each family tries first, before egui's own fallbacks.
#[derive(Clone, Copy)]
struct PrimaryFonts {
    text: &'static [&'static str],
    semibold: &'static [&'static str],
    mono: &'static [&'static str],
}

const BUNDLED_PRIMARIES: PrimaryFonts = PrimaryFonts {
    text: &[INTER],
    semibold: &[INTER_SEMIBOLD, INTER],
    mono: &[JETBRAINS_MONO],
};

/// On macOS the app uses the system's own SF Pro and SF Mono, read from the system rather
/// than bundled, so it looks native. The bundled fonts stay behind them for any missing glyph.
#[cfg(target_os = "macos")]
fn install_system_fonts(fonts: &mut FontDefinitions) -> Option<PrimaryFonts> {
    const SF_PRO_PATH: &str = "/System/Library/Fonts/SFNS.ttf";
    const SF_MONO_PATH: &str = "/System/Library/Fonts/SFNSMono.ttf";
    const REGULAR_WEIGHT: f32 = 400.0;
    const SEMIBOLD_WEIGHT: f32 = 600.0;

    let sf_pro = std::fs::read(SF_PRO_PATH).ok()?;
    let sf_mono = std::fs::read(SF_MONO_PATH).ok()?;
    insert_weighted_font(fonts, SF_PRO, sf_pro.clone(), REGULAR_WEIGHT);
    insert_weighted_font(fonts, SF_PRO_SEMIBOLD, sf_pro, SEMIBOLD_WEIGHT);
    insert_weighted_font(fonts, SF_MONO, sf_mono, REGULAR_WEIGHT);
    Some(PrimaryFonts {
        text: &[SF_PRO, INTER],
        semibold: &[SF_PRO_SEMIBOLD, INTER_SEMIBOLD],
        mono: &[SF_MONO, JETBRAINS_MONO],
    })
}

#[cfg(not(target_os = "macos"))]
fn install_system_fonts(_fonts: &mut FontDefinitions) -> Option<PrimaryFonts> {
    None
}

/// SF Pro and SF Mono are variable fonts: one file holds every weight, picked here.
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

fn with_fallbacks(primary: &[&str], fallbacks: &[String]) -> Vec<String> {
    primary
        .iter()
        .map(|name| (*name).to_owned())
        .chain(fallbacks.iter().cloned())
        .collect()
}
