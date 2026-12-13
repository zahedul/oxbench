//! Epoch Converter: the current Unix time, timestamp ↔ date in any zone, period boundaries
//! and second counts as days, hours and minutes.

mod zone_picker;

#[cfg(test)]
mod tests;

use std::time::Duration;

use crate::backend::epoch::{
    DateTime, FixedOffset, TimeUnit, Utc, Zone, compute_period_bounds, describe_calendar,
    describe_relative, detect_local_zone_name, format_iso8601, format_readable, format_rfc2822,
    format_timestamp, parse_calendar_date, parse_date_time, parse_seconds, parse_timestamp,
    split_duration,
};
use eframe::egui;

use crate::backend::clock::Clock;
use crate::components::card::{card_frame, show_card};
use crate::components::copy_button::show_copy_icon_button;
use crate::components::form::show_row_label;
use crate::components::input_row;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::{caption_text, show_label_named};
use crate::components::status::{StatusTone, show_status};
use crate::components::value_list::{ValueRow, show_value_list};
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font, text_font};
use crate::style::palette::Palette;
use zone_picker::{describe_zone, show_zone_picker};

/// Below this width the cards stack in one column.
const TWO_COLUMN_MIN_WIDTH: f32 = 820.0;
const DATE_INPUT_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
const CALENDAR_DATE_FORMAT: &str = "%Y-%m-%d";
const CARD_GAP: f32 = 16.0;
const ROW_PADDING: f32 = 8.0;
const LINE_LABEL_WIDTH: f32 = 150.0;

/// Room kept at the field's right end for the longest unit badge, "milliseconds".
const BADGE_SPACE: i8 = 124;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum View {
    #[default]
    Convert,
    Duration,
    Periods,
}

/// The ways "Copy as" writes a timestamp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Snippet {
    Unix,
    #[default]
    JavaScript,
    Python,
    Sql,
    Shell,
}

impl Snippet {
    const ALL: [Snippet; 5] = [
        Snippet::Unix,
        Snippet::JavaScript,
        Snippet::Python,
        Snippet::Sql,
        Snippet::Shell,
    ];

    const fn label(self) -> &'static str {
        match self {
            Snippet::Unix => "Unix",
            Snippet::JavaScript => "JavaScript",
            Snippet::Python => "Python",
            Snippet::Sql => "SQL",
            Snippet::Shell => "Shell",
        }
    }

    fn write(self, instant: DateTime<Utc>) -> String {
        let seconds = format_timestamp(instant, TimeUnit::Seconds);
        match self {
            Snippet::Unix => seconds,
            Snippet::JavaScript => {
                let milliseconds = format_timestamp(instant, TimeUnit::Milliseconds);
                format!("new Date({milliseconds})")
            }
            Snippet::Python => format!("datetime.fromtimestamp({seconds}, tz=timezone.utc)"),
            Snippet::Sql => format!("TO_TIMESTAMP({seconds})"),
            Snippet::Shell => format!("date -u -r {seconds}"),
        }
    }
}

const UNIT_CHOICES: [(Option<TimeUnit>, &str); 5] = [
    (None, "Auto"),
    (Some(TimeUnit::Seconds), "s"),
    (Some(TimeUnit::Milliseconds), "ms"),
    (Some(TimeUnit::Microseconds), "µs"),
    (Some(TimeUnit::Nanoseconds), "ns"),
];

pub struct EpochConverter {
    clock: Clock,
    /// Used for readable output, for dates typed without an offset, and for period boundaries.
    zone: Zone,
    local_zone_name: Option<String>,
    zone_filter: String,
    timestamp_input: String,
    /// `None` detects the unit from the number's size.
    timestamp_unit: Option<TimeUnit>,
    date_input: String,
    period_input: String,
    duration_input: String,
    view: View,
    snippet: Snippet,
    /// Set while the current time is paused, to the moment it stopped.
    paused_at: Option<DateTime<Utc>>,
}

impl Default for EpochConverter {
    fn default() -> Self {
        Self::new(Clock::System, Zone::Local)
    }
}

impl EpochConverter {
    /// Starts with every input filled from the current time, so each card shows a result at once.
    pub fn new(clock: Clock, zone: Zone) -> Self {
        let now = clock.now();
        let zoned_now = zone.to_zoned(now);
        Self {
            clock,
            zone,
            local_zone_name: detect_local_zone_name(),
            zone_filter: String::new(),
            timestamp_input: format_timestamp(now, TimeUnit::Seconds),
            timestamp_unit: None,
            date_input: zoned_now.format(DATE_INPUT_FORMAT).to_string(),
            period_input: zoned_now.format(CALENDAR_DATE_FORMAT).to_string(),
            duration_input: "90061".to_owned(),
            view: View::default(),
            snippet: Snippet::default(),
            paused_at: None,
        }
    }

    fn zone_name(&self) -> String {
        describe_zone(self.zone, self.local_zone_name.as_deref())
    }

    /// The clock's time, or the moment it was paused.
    fn shown_time(&self) -> DateTime<Utc> {
        self.paused_at.unwrap_or_else(|| self.clock.now())
    }

    fn show_current_time(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        let palette = Palette::of(ui);
        let is_paused = self.paused_at.is_some();
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    ui.horizontal(|ui| {
                        let caption = caption_text(&palette, "Current Unix time", 12.0);
                        show_label_named(ui, caption, "Current Unix time");
                        ui.add_space(4.0);
                        if is_paused {
                            show_tone_pill(ui, "PAUSED", PillTone::Neutral);
                        } else {
                            show_tone_pill(ui, "LIVE", PillTone::Success);
                        }
                    });
                    show_current_numbers(ui, now, &palette);
                    ui.label(
                        egui::RichText::new(format_readable(self.zone.to_zoned(now)))
                            .size(14.0)
                            .color(palette.text_weak),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let caption = if is_paused { "Resume" } else { "Pause" };
                    if ui.button(caption).clicked() {
                        self.paused_at = if is_paused { None } else { Some(now) };
                    }
                });
            });
        });
    }

    fn show_view_row(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        ui.horizontal(|ui| {
            show_view_tabs(
                ui,
                &mut self.view,
                &[
                    (View::Convert, "Convert"),
                    (View::Duration, "Duration"),
                    (View::Periods, "Periods"),
                ],
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                show_zone_picker(
                    ui,
                    &mut self.zone,
                    &mut self.zone_filter,
                    self.local_zone_name.as_deref(),
                    now,
                );
            });
        });
    }

    fn show_timestamp_to_date(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        let detected = parse_timestamp(&self.timestamp_input, self.timestamp_unit)
            .ok()
            .filter(|parsed| parsed.is_unit_detected)
            .map(|parsed| parsed.unit);
        show_card(ui, "Timestamp → date", |ui| {
            show_row_label(ui, "Timestamp");
            let badge = detected.map(|unit| unit.label().to_lowercase());
            let is_now_clicked = show_badged_input_row(
                ui,
                &mut self.timestamp_input,
                "1700000000",
                badge.as_deref(),
                |ui| ui.button("Now").clicked(),
            );
            if is_now_clicked {
                self.timestamp_input = format_timestamp(now, TimeUnit::Seconds);
                self.timestamp_unit = None;
            }
            ui.add_space(4.0);
            show_view_tabs(ui, &mut self.timestamp_unit, &UNIT_CHOICES);
            ui.add_space(8.0);
            let parsed = match parse_timestamp(&self.timestamp_input, self.timestamp_unit) {
                Ok(parsed) => parsed,
                Err(error) => {
                    show_status(ui, StatusTone::Error, &error.to_string());
                    return;
                }
            };
            let utc = parsed.instant.fixed_offset();
            let zoned = self.zone.to_zoned(parsed.instant);
            let utc_badge = describe_day_shift(utc, zoned);
            show_hero_row(ui, "UTC", utc_badge, &format_short(utc), HeroStyle::Date);
            if self.zone != Zone::Utc {
                show_hero_row(
                    ui,
                    &self.zone_name(),
                    None,
                    &format_short(zoned),
                    HeroStyle::Date,
                );
            }
            show_line_row(ui, "ISO 8601", &format_iso8601(zoned));
            show_line_row(ui, "Relative", &describe_relative(parsed.instant, now));
            ui.add_space(6.0);
            let more_formats =
                egui::RichText::new("More formats · RFC 2822, calendar, day of year")
                    .size(13.0)
                    .color(Palette::of(ui).accent_text);
            egui::CollapsingHeader::new(more_formats)
                .id_salt("epoch_more_formats")
                .show(ui, |ui| {
                    show_line_row(ui, "RFC 2822", &format_rfc2822(utc));
                    show_line_row(ui, "Calendar", &describe_calendar(zoned));
                });
        });
    }

    fn show_date_to_timestamp(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        let zone_name = self.zone_name();
        show_card(ui, "Date → timestamp", |ui| {
            show_row_label(ui, "Date and time");
            let is_now_clicked =
                show_input_row(ui, &mut self.date_input, "2024-03-15 14:30:00", |ui| {
                    ui.button("Now").clicked()
                });
            if is_now_clicked {
                self.date_input = self
                    .zone
                    .to_zoned(now)
                    .format(DATE_INPUT_FORMAT)
                    .to_string();
            }
            ui.add_space(4.0);
            let parsed = parse_date_time(&self.date_input, self.zone);
            let palette = Palette::of(ui);
            ui.horizontal_wrapped(|ui| {
                if parsed.is_ok() {
                    show_tone_pill(ui, "Valid", PillTone::Success);
                }
                ui.label(
                    egui::RichText::new(format!(
                        "Read in {zone_name} unless it has an offset (Z, +02:00)."
                    ))
                    .color(palette.text_weak),
                );
            });
            ui.add_space(4.0);
            let instant = match parsed {
                Ok(instant) => instant,
                Err(error) => {
                    show_status(ui, StatusTone::Error, &error.to_string());
                    return;
                }
            };
            show_hero_row(
                ui,
                "Seconds",
                None,
                &format_timestamp(instant, TimeUnit::Seconds),
                HeroStyle::Number,
            );
            show_hero_row(
                ui,
                "Milliseconds",
                None,
                &format_timestamp(instant, TimeUnit::Milliseconds),
                HeroStyle::Number,
            );
            show_line_row(
                ui,
                "ISO 8601 (UTC)",
                &format_iso8601(instant.fixed_offset()),
            );
            show_line_row(
                ui,
                &zone_name,
                &format_readable(self.zone.to_zoned(instant)),
            );
            ui.add_space(10.0);
            show_row_label(ui, "Copy as");
            show_view_tabs(
                ui,
                &mut self.snippet,
                &Snippet::ALL.map(|snippet| (snippet, snippet.label())),
            );
            ui.add_space(4.0);
            show_snippet(ui, &self.snippet.write(instant));
        });
    }

    fn show_period_bounds(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        let zone_name = self.zone_name();
        show_card(ui, "Start and end of period", |ui| {
            let is_today_clicked = show_input_row(ui, &mut self.period_input, "2024-03-15", |ui| {
                ui.button("Today").clicked()
            });
            if is_today_clicked {
                self.period_input = self
                    .zone
                    .to_zoned(now)
                    .format(CALENDAR_DATE_FORMAT)
                    .to_string();
            }
            ui.weak(format!(
                "Boundaries in {zone_name}. End is the last second of the period."
            ));
            ui.add_space(4.0);
            let bounds = parse_calendar_date(&self.period_input)
                .and_then(|date| compute_period_bounds(date, self.zone));
            let bounds = match bounds {
                Ok(bounds) => bounds,
                Err(error) => {
                    show_status(ui, StatusTone::Error, &error.to_string());
                    return;
                }
            };
            let periods = [
                ("Day", bounds.day),
                ("Month", bounds.month),
                ("Year", bounds.year),
            ];
            let rows: Vec<ValueRow> = periods
                .into_iter()
                .flat_map(|(name, period)| {
                    [
                        ValueRow::new(
                            format!("{name} start"),
                            format_timestamp(period.start, TimeUnit::Seconds),
                        ),
                        ValueRow::new(
                            format!("{name} end"),
                            format_timestamp(period.end, TimeUnit::Seconds),
                        ),
                    ]
                })
                .collect();
            show_value_list(ui, &rows);
        });
    }

    fn show_duration(&mut self, ui: &mut egui::Ui) {
        show_card(ui, "Seconds to duration", |ui| {
            show_input_row(ui, &mut self.duration_input, "90061", |_| {});
            ui.add_space(4.0);
            let total_seconds = match parse_seconds(&self.duration_input) {
                Ok(total_seconds) => total_seconds,
                Err(error) => {
                    show_status(ui, StatusTone::Error, &error.to_string());
                    return;
                }
            };
            let parts = split_duration(total_seconds);
            let rows = [
                ValueRow::new("Duration", parts.describe()),
                ValueRow::new("Clock", parts.format_clock()),
                ValueRow::new("Minutes", format_fraction(total_seconds, 60)),
                ValueRow::new("Hours", format_fraction(total_seconds, 3_600)),
                ValueRow::new("Days", format_fraction(total_seconds, 86_400)),
            ];
            show_value_list(ui, &rows);
        });
    }
}

impl Tool for EpochConverter {
    fn ui(&mut self, ui: &mut egui::Ui) {
        let now = self.shown_time();
        if self.clock.is_ticking() && self.paused_at.is_none() {
            let until_next_second = 1_000 - u64::from(now.timestamp_subsec_millis());
            ui.ctx()
                .request_repaint_after(Duration::from_millis(until_next_second));
        }
        egui::ScrollArea::vertical()
            .id_salt("epoch_scroll")
            .auto_shrink(false)
            .show(ui, |ui| {
                self.show_current_time(ui, now);
                ui.add_space(CARD_GAP);
                self.show_view_row(ui, now);
                ui.add_space(CARD_GAP);
                match self.view {
                    View::Convert => self.show_converters(ui, now),
                    View::Duration => self.show_duration(ui),
                    View::Periods => self.show_period_bounds(ui, now),
                }
            });
    }
}

impl EpochConverter {
    fn show_converters(&mut self, ui: &mut egui::Ui, now: DateTime<Utc>) {
        if ui.available_width() < TWO_COLUMN_MIN_WIDTH {
            self.show_timestamp_to_date(ui, now);
            ui.add_space(CARD_GAP);
            self.show_date_to_timestamp(ui, now);
            return;
        }
        ui.spacing_mut().item_spacing.x = CARD_GAP;
        ui.columns(2, |columns| {
            self.show_timestamp_to_date(&mut columns[0], now);
            self.show_date_to_timestamp(&mut columns[1], now);
        });
    }
}

fn show_current_numbers(ui: &mut egui::Ui, now: DateTime<Utc>, palette: &Palette) {
    ui.horizontal(|ui| {
        let seconds = format_timestamp(now, TimeUnit::Seconds);
        ui.label(
            egui::RichText::new(&seconds)
                .font(mono_font(48.0, Weight::Bold))
                .color(palette.accent_text),
        );
        show_copy_icon_button(ui, "Copy current seconds", &seconds);
        ui.add_space(24.0);
        let milliseconds = format_timestamp(now, TimeUnit::Milliseconds);
        ui.label(
            egui::RichText::new(&milliseconds)
                .font(mono_font(24.0, Weight::Medium))
                .color(palette.text),
        );
        ui.label(
            egui::RichText::new("ms")
                .font(mono_font(14.0, Weight::Medium))
                .color(palette.text_weak),
        );
        show_copy_icon_button(ui, "Copy current milliseconds", &milliseconds);
    });
}

/// "Fri, 11 Dec 2026, 20:24:34": short enough to read at a glance.
fn format_short(time: DateTime<FixedOffset>) -> String {
    time.format("%a, %d %b %Y, %H:%M:%S").to_string()
}

/// Whether the UTC date falls on the day before or after the date in the chosen zone.
fn describe_day_shift(
    utc: DateTime<FixedOffset>,
    zoned: DateTime<FixedOffset>,
) -> Option<&'static str> {
    match utc.date_naive().cmp(&zoned.date_naive()) {
        std::cmp::Ordering::Less => Some("previous day"),
        std::cmp::Ordering::Greater => Some("next day"),
        std::cmp::Ordering::Equal => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeroStyle {
    Date,
    Number,
}

/// A result in large type with its label above and a copy button on the right.
fn show_hero_row(
    ui: &mut egui::Ui,
    label: &str,
    badge: Option<&str>,
    value: &str,
    style: HeroStyle,
) {
    let palette = Palette::of(ui);
    show_row_divider(ui, &palette);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(label)
                        .size(13.0)
                        .color(palette.text_weak),
                );
                if let Some(badge) = badge {
                    show_tone_pill(ui, badge, PillTone::Warning);
                }
            });
            let font = match style {
                HeroStyle::Date => text_font(24.0, Weight::Bold),
                HeroStyle::Number => mono_font(24.0, Weight::Bold),
            };
            ui.label(
                egui::RichText::new(value)
                    .font(font)
                    .color(palette.text_strong),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            show_copy_icon_button(ui, &format!("Copy {label}"), value);
        });
    });
    ui.add_space(ROW_PADDING);
}

/// A label and a monospace value on one line, with a copy button on the right.
fn show_line_row(ui: &mut egui::Ui, label: &str, value: &str) {
    let palette = Palette::of(ui);
    show_row_divider(ui, &palette);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(LINE_LABEL_WIDTH, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(LINE_LABEL_WIDTH);
                ui.label(
                    egui::RichText::new(label)
                        .size(13.0)
                        .color(palette.text_weak),
                );
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            show_copy_icon_button(ui, &format!("Copy {label}"), value);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(value)
                            .font(mono_font(14.0, Weight::Medium))
                            .color(palette.text),
                    )
                    .wrap(),
                );
            });
        });
    });
    ui.add_space(ROW_PADDING);
}

fn show_row_divider(ui: &mut egui::Ui, palette: &Palette) {
    let top = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        top,
        egui::Stroke::new(1.0, palette.divider),
    );
    ui.add_space(ROW_PADDING);
}

/// A line of code in a framed box, with a copy button.
fn show_snippet(ui: &mut egui::Ui, code: &str) {
    let palette = Palette::of(ui);
    egui::Frame::default()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(code)
                        .font(mono_font(13.5, Weight::Medium))
                        .color(palette.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    show_copy_icon_button(ui, "Copy snippet", code);
                });
            });
        });
}

/// A monospace input that fills the row after `add_trailing` places its controls on the right.
/// Controls go right to left, so add the rightmost first.
fn show_input_row<R>(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    add_trailing: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    show_badged_input_row(ui, text, hint, None, add_trailing)
}

/// Like `show_input_row`, with `badge` shown as a pill inside the field's right end.
fn show_badged_input_row<R>(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    badge: Option<&str>,
    add_trailing: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let right_margin = if badge.is_some() { BADGE_SPACE } else { 10 };
    let input = egui::TextEdit::singleline(text)
        .align(egui::Align2::LEFT_CENTER)
        .font(egui::TextStyle::Monospace)
        .hint_text(hint)
        .margin(egui::Margin {
            left: 12,
            right: right_margin,
            top: 0,
            bottom: 0,
        });
    let (response, trailing) = input_row::show_input_row(ui, input, add_trailing);
    if let Some(badge) = badge {
        let inner = response.rect.shrink2(egui::vec2(6.0, 0.0));
        let mut badge_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        show_tone_pill(&mut badge_ui, badge, PillTone::Success);
    }
    trailing
}

/// `90061 / 60` as `1501.017`, trimmed of trailing zeros.
#[allow(
    clippy::cast_precision_loss,
    reason = "shown to three decimals; precision loss starts beyond 2^53 seconds"
)]
fn format_fraction(total_seconds: i64, unit_seconds: i64) -> String {
    let value = total_seconds as f64 / unit_seconds as f64;
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}
