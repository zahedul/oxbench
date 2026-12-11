//! Rounded badges: a status with a dot, or a plain label.

use eframe::egui::{self, Align2, Sense, Shadow, Stroke};

use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;

const DOT_SIZE: f32 = 7.0;

/// A small outlined badge, such as "13 tools" or "OFFLINE", with an optional leading dot or
/// icon. Light uses sentence case in Inter; dark uses uppercase monospace.
pub struct Badge<'a> {
    pub text: &'a str,
    pub icon: Option<&'a str>,
    pub has_dot: bool,
}

pub fn show_badge(ui: &mut egui::Ui, badge: &Badge<'_>) -> egui::Response {
    let palette = Palette::of(ui);
    let (text, font, letter_spacing) = if palette.is_dark {
        (
            badge.text.to_uppercase(),
            mono_font(11.5, Weight::Medium),
            1.15,
        )
    } else {
        (
            badge.text.to_owned(),
            text_font(13.0, Weight::Semibold),
            0.0,
        )
    };
    let mut job = egui::text::LayoutJob::single_section(
        text,
        egui::TextFormat {
            font_id: font,
            color: palette.text,
            extra_letter_spacing: letter_spacing,
            ..Default::default()
        },
    );
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    let has_lead = badge.has_dot || badge.icon.is_some();
    let lead_width = if has_lead { 15.0 } else { 0.0 };
    let height = if palette.is_dark { 30.0 } else { 32.0 };
    let left_pad = if has_lead { 11.0 } else { 14.0 };
    let width = left_pad + lead_width + galley.size().x + 14.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let painter = ui.painter();
    let (fill, border) = if palette.is_dark {
        (palette.button, palette.border)
    } else {
        (egui::Color32::from_white_alpha(191), palette.card_border)
    };
    painter.rect(
        rect,
        height / 2.0,
        fill,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    let lead_center = egui::pos2(rect.left() + left_pad + 5.0, rect.center().y);
    if badge.has_dot {
        paint_dot(painter, lead_center, palette.success, palette.is_dark);
    } else if let Some(icon) = badge.icon {
        painter.text(
            lead_center,
            Align2::CENTER_CENTER,
            icon,
            crate::style::fonts::icon_font(15.0),
            palette.accent_text,
        );
    }
    let text_pos = egui::pos2(
        rect.left() + left_pad + lead_width,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_pos, galley, palette.text);
    response
}

/// A filled status pill with a dot, such as "Valid timestamp". Long text wraps inside it.
pub fn show_status_pill(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let palette = Palette::of(ui);
    egui::Frame::default()
        .fill(palette.success_soft)
        .corner_radius(14)
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (dot, _) =
                    ui.allocate_exact_size(egui::vec2(DOT_SIZE, DOT_SIZE), Sense::hover());
                paint_dot(ui.painter(), dot.center(), palette.success, palette.is_dark);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(text)
                            .font(text_font(12.5, Weight::Semibold))
                            .color(palette.success_text),
                    )
                    .wrap(),
                );
            });
        })
        .response
}

/// A status dot, with a soft glow in the dark theme.
pub fn paint_dot(
    painter: &egui::Painter,
    center: egui::Pos2,
    color: egui::Color32,
    has_glow: bool,
) {
    if has_glow {
        let rect = egui::Rect::from_center_size(center, egui::vec2(DOT_SIZE, DOT_SIZE));
        let glow = Shadow {
            offset: [0, 0],
            blur: 8,
            spread: 0,
            color: color.gamma_multiply(0.8),
        };
        painter.add(glow.as_shape(rect, DOT_SIZE / 2.0));
    }
    painter.circle_filled(center, DOT_SIZE / 2.0, color);
}

const STATE_PILL_HEIGHT: f32 = 30.0;

/// A one-line status pill with a dot: green when `is_good`, red otherwise.
pub fn show_state_pill(ui: &mut egui::Ui, text: &str, is_good: bool) -> egui::Response {
    let tone = if is_good {
        PillTone::Success
    } else {
        PillTone::Error
    };
    show_tone_pill(ui, text, tone)
}

/// The colour of a status pill.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillTone {
    Success,
    Error,
    Warning,
    Accent,
    Neutral,
}

/// A one-line pill with a coloured dot.
pub fn show_tone_pill(ui: &mut egui::Ui, text: &str, tone: PillTone) -> egui::Response {
    let palette = Palette::of(ui);
    let (fill, dot, color) = match tone {
        PillTone::Success => (palette.success_soft, palette.success, palette.success_text),
        PillTone::Error => (palette.error_soft, palette.error, palette.error),
        PillTone::Warning => (
            palette.warning.gamma_multiply(0.14),
            palette.warning,
            palette.warning,
        ),
        PillTone::Accent => (palette.accent_soft, palette.accent, palette.accent_text),
        PillTone::Neutral => (palette.hover_tint, palette.text_faint, palette.text_weak),
    };
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        text_font(12.5, Weight::Semibold),
        egui::Color32::PLACEHOLDER,
    );
    let width = 12.0 + DOT_SIZE + 6.0 + galley.size().x + 12.0;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, STATE_PILL_HEIGHT), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    let painter = ui.painter();
    painter.rect_filled(rect, STATE_PILL_HEIGHT / 2.0, fill);
    let dot_center = egui::pos2(rect.left() + 12.0 + DOT_SIZE / 2.0, rect.center().y);
    paint_dot(painter, dot_center, dot, palette.is_dark);
    let text_pos = egui::pos2(
        rect.left() + 12.0 + DOT_SIZE + 6.0,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_pos, galley, color);
    response
}
