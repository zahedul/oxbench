//! JWT Decoder: the token on the left with signature verification; its timing, header,
//! payload and claims on the right.

mod token_editor;

#[cfg(test)]
mod tests;

use crate::backend::epoch::{DateTime, Utc, describe_relative, format_readable};
use crate::backend::json::{FormatOptions, Value, format_pretty};
use crate::backend::jwt::{
    ClaimRow, DecodedJwt, KeyKind, Payload, SecretEncoding, TokenTiming, check_timing, decode_jwt,
    describe_claims, key_kind_for, verify_signature,
};
use crate::backend::{CoreError, CoreResult};
use eframe::egui;

use crate::backend::cached::Cached;
use crate::backend::clock::Clock;
use crate::components::card::card_frame;
use crate::components::chip::show_switch;
use crate::components::copy_button::show_copy_text_button;
use crate::components::form::show_row_label;
use crate::components::icon_button::primary_button;
use crate::components::json_highlight::show_json_block;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::value_list::{ValueRow, show_value_list};
use crate::panels::tool::Tool;
use crate::style::palette::Palette;
use token_editor::show_token_editor;

/// HS256, signed with `SAMPLE_SECRET`, expiring on 2100-01-01.
const SAMPLE_TOKEN: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.\
eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkFkYSBMb3ZlbGFjZSIsImVtYWlsIjoiYWRhQGV4YW1wbGUuY29tIiwicm9sZXMiOlsiYWRtaW4iLCJlZGl0b3IiXSwiaWF0IjoxNzAwMDAwMDAwLCJuYmYiOjE3MDAwMDAwMDAsImV4cCI6NDEwMjQ0NDgwMH0.\
5oZySYSEHtitx76e9haqbX5TeysbVWZhzvGAPy2JkwY";
const SAMPLE_SECRET: &str = "oxbench-sample-secret";

const MIN_BODY_HEIGHT: f32 = 160.0;
const KEY_EDITOR_ROWS: usize = 6;
const CARD_GAP: f32 = 16.0;
const TOKEN_SHARE: f32 = 0.5;
const MIN_TOKEN_WIDTH: f32 = 340.0;
const FIELD_HEIGHT: f32 = 40.0;
const TITLE_ROW_HEIGHT: f32 = 28.0;

/// A decoded token with everything the right-hand pane shows, computed once per token.
struct DecodedView {
    jwt: DecodedJwt,
    header_json: String,
    payload_text: String,
    claims: Vec<ClaimRow>,
}

type VerifyKey = (String, String, SecretEncoding);

pub struct JwtDecoder {
    clock: Clock,
    token_input: String,
    key_input: String,
    secret_encoding: SecretEncoding,
    decoded: Option<Cached<String, CoreResult<DecodedView>>>,
    verification: Option<Cached<VerifyKey, CoreResult<bool>>>,
}

impl Default for JwtDecoder {
    fn default() -> Self {
        Self::new(Clock::System)
    }
}

impl JwtDecoder {
    pub fn new(clock: Clock) -> Self {
        Self {
            clock,
            token_input: String::new(),
            key_input: String::new(),
            secret_encoding: SecretEncoding::default(),
            decoded: None,
            verification: None,
        }
    }

    fn refresh_decoded(&mut self) {
        let is_fresh = self
            .decoded
            .as_ref()
            .is_some_and(|cached| cached.key == self.token_input);
        if is_fresh {
            return;
        }
        self.decoded = Some(Cached {
            key: self.token_input.clone(),
            value: decode_jwt(&self.token_input).map(build_view),
        });
    }

    fn decoded_view(&self) -> Option<&DecodedView> {
        self.decoded.as_ref()?.value.as_ref().ok()
    }

    fn refresh_verification(&mut self) {
        let Some(view) = self.decoded_view() else {
            self.verification = None;
            return;
        };
        let key = (
            view.jwt.token.clone(),
            self.key_input.clone(),
            self.secret_encoding,
        );
        let is_fresh = self
            .verification
            .as_ref()
            .is_some_and(|cached| cached.key == key);
        if is_fresh {
            return;
        }
        let value = verify_signature(&view.jwt, &self.key_input, self.secret_encoding);
        self.verification = Some(Cached { key, value });
    }

    fn load_sample(&mut self) {
        SAMPLE_TOKEN.clone_into(&mut self.token_input);
        SAMPLE_SECRET.clone_into(&mut self.key_input);
        self.secret_encoding = SecretEncoding::Text;
    }

    fn show_token_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let algorithm = self
            .decoded_view()
            .and_then(|view| view.jwt.algorithm.clone());
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_title_row(ui, "JWT token", |ui| {
                let note = algorithm
                    .as_deref()
                    .map_or("Paste a token to decode".to_owned(), |name| {
                        format!("Signed with {name}")
                    });
                ui.label(
                    egui::RichText::new(note)
                        .size(12.0)
                        .color(palette.text_weak),
                );
            });
            ui.add_space(10.0);
            show_token_editor(ui, &mut self.token_input);
            ui.add_space(10.0);
            if self.token_input.trim().is_empty() {
                ui.weak("Paste a token to decode it.");
            } else if let Some(Cached {
                value: Err(error), ..
            }) = &self.decoded
            {
                show_status(ui, StatusTone::Error, &error.to_string());
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    show_tone_pill(ui, "Header", PillTone::Error);
                    show_tone_pill(ui, "Payload", PillTone::Success);
                    show_tone_pill(ui, "Signature", PillTone::Neutral);
                });
            }
            ui.add_space(10.0);
            let mut is_sample_clicked = false;
            let mut is_clear_clicked = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                is_sample_clicked = ui
                    .add(primary_button(ui, "Load sample"))
                    .on_hover_text("Load an HS256 token and its secret")
                    .clicked();
                is_clear_clicked = ui.button("Clear").clicked();
            });
            if is_sample_clicked {
                self.load_sample();
            }
            if is_clear_clicked {
                self.token_input.clear();
                self.key_input.clear();
            }
        });
    }

    fn show_verify_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let algorithm = self
            .decoded_view()
            .map(|view| view.jwt.algorithm.clone().unwrap_or_default());
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Verify signature");
            ui.add_space(4.0);
            let Some(algorithm) = algorithm else {
                ui.weak("Decode a token to check its signature.");
                return;
            };
            let verification = self.verification.as_ref().map(|cached| &cached.value);
            let Some(key_kind) = key_kind_for(&algorithm) else {
                show_verification(ui, verification, "", &algorithm);
                return;
            };
            match key_kind {
                KeyKind::Secret => self.show_secret_field(ui, &algorithm),
                KeyKind::PublicKey => self.show_public_key_field(ui, &algorithm),
            }
            if self.key_input.trim().is_empty() {
                return;
            }
            let wrong_key_message = match key_kind {
                KeyKind::Secret => "Signature does not match this secret.",
                KeyKind::PublicKey => "Signature does not match this key.",
            };
            let verification = self.verification.as_ref().map(|cached| &cached.value);
            ui.add_space(4.0);
            show_verification(ui, verification, wrong_key_message, &algorithm);
        });
    }

    fn show_secret_field(&mut self, ui: &mut egui::Ui, algorithm: &str) {
        let label = show_row_label(ui, &format!("Secret ({algorithm})"));
        let _ = ui
            .add_sized(
                [ui.available_width(), FIELD_HEIGHT],
                egui::TextEdit::singleline(&mut self.key_input)
                    .align(egui::Align2::LEFT_CENTER)
                    .id_salt("jwt_secret")
                    .font(egui::TextStyle::Monospace)
                    .hint_text("The shared secret")
                    .align(egui::Align2::LEFT_CENTER),
            )
            .labelled_by(label.id);
        let mut is_base64 = self.secret_encoding == SecretEncoding::Base64;
        if show_switch(ui, &mut is_base64, "Secret is Base64") {
            self.secret_encoding = if is_base64 {
                SecretEncoding::Base64
            } else {
                SecretEncoding::Text
            };
        }
    }

    fn show_public_key_field(&mut self, ui: &mut egui::Ui, algorithm: &str) {
        let label = show_row_label(ui, &format!("Public key ({algorithm})"));
        let _ = ui
            .add(
                egui::TextEdit::multiline(&mut self.key_input)
                    .id_salt("jwt_public_key")
                    .code_editor()
                    .hint_text("-----BEGIN PUBLIC KEY-----")
                    .desired_width(f32::INFINITY)
                    .desired_rows(KEY_EDITOR_ROWS),
            )
            .labelled_by(label.id);
        ui.label(
            egui::RichText::new(format!(
                "{algorithm} uses a public key: PEM, JWK or JWK Set."
            ))
            .size(12.0)
            .color(Palette::of(ui).text_faint),
        );
    }

    fn show_decoded_cards(&self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let Some(view) = self.decoded_view() else {
            card_frame(&palette).show(ui, |ui| {
                ui.set_width(ui.available_width());
                show_section_title(ui, "Decoded");
                ui.add_space(8.0);
                ui.weak("The header, payload and claims appear here.");
            });
            return;
        };
        show_json_card(ui, "Header", "JOSE", "Copy header", &view.header_json);
        let payload_note = if view.claims.is_empty() {
            "Text"
        } else {
            "Claims"
        };
        let is_json = matches!(view.jwt.payload, Payload::Json(_));
        if is_json {
            show_json_card(
                ui,
                "Payload",
                payload_note,
                "Copy payload",
                &view.payload_text,
            );
        } else {
            show_text_card(
                ui,
                "Payload",
                payload_note,
                "Copy payload",
                &view.payload_text,
            );
        }
        let Payload::Json(payload) = &view.jwt.payload else {
            return;
        };
        let now = self.clock.now();
        show_time_card(ui, payload, &view.claims, now);
        if view.claims.is_empty() {
            return;
        }
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, "All claims");
            ui.add_space(8.0);
            let rows: Vec<ValueRow> = view
                .claims
                .iter()
                .map(|claim| describe_claim_row(claim, now))
                .collect();
            show_value_list(ui, &rows);
        });
    }
}

impl Tool for JwtDecoder {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.refresh_decoded();
        self.refresh_verification();
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let left_width = ((ui.available_width() - CARD_GAP) * TOKEN_SHARE).max(MIN_TOKEN_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(left_width, height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("jwt_token_pane")
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = CARD_GAP;
                            self.show_token_card(ui);
                            self.show_verify_card(ui);
                        });
                    });
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("jwt_decoded_pane")
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = CARD_GAP;
                            self.show_decoded_cards(ui);
                        });
                    });
            });
        });
        // Text typed this frame is decoded on the next one, so ask for it straight away.
        if self
            .decoded
            .as_ref()
            .is_some_and(|cached| cached.key != self.token_input)
        {
            ui.ctx().request_repaint();
        }
    }
}

fn show_card_title_row(ui: &mut egui::Ui, title: &str, note: &str, copy_label: &str, text: &str) {
    let palette = Palette::of(ui);
    show_title_row(ui, title, |ui| {
        show_copy_text_button(ui, copy_label, text);
        ui.label(
            egui::RichText::new(note)
                .size(12.0)
                .color(palette.text_weak),
        );
    });
}

/// The card title on the left and `add_right` laid out from the right, in one short row.
fn show_title_row(ui: &mut egui::Ui, title: &str, add_right: impl FnOnce(&mut egui::Ui)) {
    let size = egui::vec2(ui.available_width(), TITLE_ROW_HEIGHT);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            show_section_title(ui, title);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add_right);
        },
    );
}

fn show_json_card(ui: &mut egui::Ui, title: &str, note: &str, copy_label: &str, json: &str) {
    let palette = Palette::of(ui);
    card_frame(&palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        show_card_title_row(ui, title, note, copy_label, json);
        ui.add_space(8.0);
        show_json_block(ui, json);
    });
}

fn show_text_card(ui: &mut egui::Ui, title: &str, note: &str, copy_label: &str, text: &str) {
    let palette = Palette::of(ui);
    card_frame(&palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        show_card_title_row(ui, title, note, copy_label, text);
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(egui::RichText::new(text).monospace().color(palette.text))
                .selectable(true)
                .wrap(),
        );
    });
}

/// The time claims with readable dates, then whether the token is usable now.
fn show_time_card(ui: &mut egui::Ui, payload: &Value, claims: &[ClaimRow], now: DateTime<Utc>) {
    let palette = Palette::of(ui);
    let rows: Vec<ValueRow> = claims
        .iter()
        .filter_map(|claim| {
            let time = claim.time?;
            let label = match claim.meaning {
                Some(meaning) => format!("{meaning} ({})", claim.name),
                None => claim.name.clone(),
            };
            Some(ValueRow::new(label, format_claim_time(time)).without_copy())
        })
        .collect();
    card_frame(&palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        show_section_title(ui, "Time claims");
        ui.add_space(8.0);
        if !rows.is_empty() {
            show_value_list(ui, &rows);
            ui.add_space(10.0);
        }
        let (tone, pill, text) = describe_timing(check_timing(payload, now), now);
        ui.horizontal_wrapped(|ui| {
            show_tone_pill(ui, pill, tone);
            ui.label(
                egui::RichText::new(text)
                    .size(12.5)
                    .color(palette.text_weak),
            );
        });
    });
}

fn build_view(jwt: DecodedJwt) -> DecodedView {
    let header_json = pretty_json(&jwt.header);
    let (payload_text, claims) = match &jwt.payload {
        Payload::Json(value) => (pretty_json(value), describe_claims(value)),
        Payload::Text(text) => (text.clone(), Vec::new()),
    };
    DecodedView {
        jwt,
        header_json,
        payload_text,
        claims,
    }
}

/// Formatting a parsed value cannot fail in practice; the compact form is the fallback.
fn pretty_json(value: &Value) -> String {
    format_pretty(value, FormatOptions::default()).unwrap_or_else(|_| value.to_string())
}

fn show_verification(
    ui: &mut egui::Ui,
    result: Option<&CoreResult<bool>>,
    wrong_key_message: &str,
    algorithm: &str,
) {
    let palette = Palette::of(ui);
    let (pill, tone, note) = match result {
        Some(Ok(true)) => (
            "Signature valid",
            PillTone::Success,
            format!("Verified locally with {algorithm}"),
        ),
        Some(Ok(false)) => (
            "Signature invalid",
            PillTone::Error,
            wrong_key_message.to_owned(),
        ),
        Some(Err(CoreError::InvalidInput(message) | CoreError::InvalidJson { message, .. })) => {
            show_status(ui, StatusTone::Error, message);
            return;
        }
        None => return,
    };
    ui.horizontal_wrapped(|ui| {
        show_tone_pill(ui, pill, tone);
        ui.label(
            egui::RichText::new(note)
                .size(12.5)
                .color(palette.text_weak),
        );
    });
}

fn format_claim_time(time: DateTime<Utc>) -> String {
    time.format("%a, %d %b %Y, %H:%M:%S UTC").to_string()
}

/// The pill and the sentence for whether the token can be used at `now`.
fn describe_timing(timing: TokenTiming, now: DateTime<Utc>) -> (PillTone, &'static str, String) {
    match timing {
        TokenTiming::NoExpiry => (
            PillTone::Neutral,
            "No expiry",
            "No expiry: the token has no exp claim.".to_owned(),
        ),
        TokenTiming::Active { expires_at } => (
            PillTone::Success,
            "Token active",
            format!("Active · expires {}", describe_relative(expires_at, now)),
        ),
        TokenTiming::Expired { expired_at } => (
            PillTone::Error,
            "Token expired",
            format!("Expired {}", describe_relative(expired_at, now)),
        ),
        TokenTiming::NotYetValid { valid_from } => (
            PillTone::Warning,
            "Not valid yet",
            format!(
                "Not valid yet · starts {}",
                describe_relative(valid_from, now)
            ),
        ),
    }
}

fn describe_claim_row(claim: &ClaimRow, now: DateTime<Utc>) -> ValueRow {
    let label = match claim.meaning {
        Some(meaning) => format!("{} · {meaning}", claim.name),
        None => claim.name.clone(),
    };
    let value = match claim.time {
        Some(time) => format!(
            "{} · {} ({})",
            claim.value,
            format_readable(time.fixed_offset()),
            describe_relative(time, now)
        ),
        None => claim.value.clone(),
    };
    ValueRow::new(label, value).copying(&claim.value)
}
