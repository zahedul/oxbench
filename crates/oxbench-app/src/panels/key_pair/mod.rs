//! Key Pair Generator: Ed25519, ECDSA and RSA keys in OpenSSH and PEM formats, made locally.

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use crate::backend::CoreResult;
use crate::backend::keypair::{KeyAlgorithm, KeyPair, generate_key_pair};
use eframe::egui;
use eframe::egui::text::LayoutJob;

use crate::backend::save_file::{Readers, SaveOutcome, save_with_dialog};
use crate::backend::tasks::JobSlot;
use crate::components::card::card_frame;
use crate::components::copy_button::show_copy_text_button;
use crate::components::form::show_row_label;
use crate::components::icon_button::primary_button;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::value_list::{ValueRow, show_value_list};
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

const MIN_BODY_HEIGHT: f32 = 200.0;
const CARD_GAP: f32 = 16.0;
const SETTINGS_SHARE: f32 = 0.42;
const MIN_SETTINGS_WIDTH: f32 = 320.0;
const FIELD_HEIGHT: f32 = 40.0;
const BUTTON_HEIGHT: f32 = 40.0;
const KEY_FONT_SIZE: f32 = 12.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum KeyFormat {
    #[default]
    OpenSsh,
    Pem,
}

impl KeyFormat {
    const ALL: [KeyFormat; 2] = [KeyFormat::OpenSsh, KeyFormat::Pem];

    const fn label(self) -> &'static str {
        match self {
            KeyFormat::OpenSsh => "OpenSSH",
            KeyFormat::Pem => "PEM (PKCS #8 and SPKI)",
        }
    }
}

struct KeyOutcome {
    key_pair: CoreResult<KeyPair>,
    took: Duration,
}

#[derive(Default)]
pub struct KeyPairGenerator {
    algorithm: KeyAlgorithm,
    comment: String,
    key_format: KeyFormat,
    job: JobSlot<KeyOutcome>,
    /// The algorithm of the running or finished job, for its progress message.
    job_algorithm: KeyAlgorithm,
    save_outcome: Option<SaveOutcome>,
}

impl KeyPairGenerator {
    fn start_generating(&mut self, ctx: &egui::Context) {
        let algorithm = self.algorithm;
        let comment = self.comment.clone();
        self.job_algorithm = algorithm;
        self.save_outcome = None;
        self.job.start(ctx, move || {
            let started = Instant::now();
            let key_pair = generate_key_pair(algorithm, &comment, &mut rand::rng());
            KeyOutcome {
                key_pair,
                took: started.elapsed(),
            }
        });
    }

    #[cfg(test)]
    fn key_pair(&self) -> Option<&KeyPair> {
        self.job.finished()?.key_pair.as_ref().ok()
    }

    fn show_settings_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let mut is_generate_clicked = false;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            show_section_title(ui, "Settings");
            ui.add_space(4.0);
            show_row_label(ui, "Algorithm");
            let mut family = KeyFamily::of(self.algorithm);
            let families = KeyFamily::ALL.map(|family| (family, family.label()));
            show_view_tabs(ui, &mut family, &families);
            if family != KeyFamily::of(self.algorithm) {
                self.algorithm = family.default_algorithm();
            }
            self.show_variant_combo(ui, family);
            let label = show_row_label(ui, "Format");
            let combo = egui::ComboBox::from_id_salt("key_pair_format")
                .width(ui.available_width())
                .selected_text(self.key_format.label())
                .show_ui(ui, |ui| {
                    for format in KeyFormat::ALL {
                        ui.selectable_value(&mut self.key_format, format, format.label());
                    }
                });
            let _ = combo.response.labelled_by(label.id);
            let label = show_row_label(ui, "Comment");
            let _ = ui
                .add_sized(
                    [ui.available_width(), FIELD_HEIGHT],
                    egui::TextEdit::singleline(&mut self.comment)
                        .align(egui::Align2::LEFT_CENTER)
                        .id_salt("key_pair_comment")
                        .hint_text("you@laptop")
                        .align(egui::Align2::LEFT_CENTER),
                )
                .labelled_by(label.id);
            ui.add_space(6.0);
            let is_running = self.job.is_running();
            let button = primary_button(ui, "Generate key pair");
            is_generate_clicked = ui
                .add_enabled_ui(!is_running, |ui| {
                    ui.add_sized([ui.available_width(), BUTTON_HEIGHT], button)
                })
                .inner
                .clicked();
            if is_running {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak(describe_progress(self.job_algorithm));
                });
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                show_tone_pill(ui, "Local", PillTone::Success);
                let took = self
                    .job
                    .finished()
                    .map_or_else(String::new, |outcome| describe_duration(outcome.took));
                ui.label(
                    egui::RichText::new(format!(
                        "Keys are created on this device and never uploaded. {took}"
                    ))
                    .size(12.5)
                    .color(palette.text_weak),
                );
            });
        });
        if is_generate_clicked {
            self.start_generating(ui.ctx());
        }
    }

    /// Key size for RSA, curve for ECDSA; Ed25519 has only one curve.
    fn show_variant_combo(&mut self, ui: &mut egui::Ui, family: KeyFamily) {
        let title = match family {
            KeyFamily::Rsa => "Key size",
            KeyFamily::Ec | KeyFamily::Ed25519 => "Curve",
        };
        let label = show_row_label(ui, title);
        let variants = family.algorithms();
        let selected = variant_label(self.algorithm);
        let combo = ui
            .add_enabled_ui(variants.len() > 1, |ui| {
                egui::ComboBox::from_id_salt("key_pair_variant")
                    .width(ui.available_width())
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for algorithm in variants {
                            ui.selectable_value(
                                &mut self.algorithm,
                                *algorithm,
                                variant_label(*algorithm),
                            );
                        }
                    })
            })
            .inner;
        let _ = combo.response.labelled_by(label.id);
    }

    fn show_key_cards(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        let key_pair = match &self.job {
            JobSlot::Finished(KeyOutcome {
                key_pair: Ok(key_pair),
                ..
            }) => key_pair.clone(),
            JobSlot::Finished(KeyOutcome {
                key_pair: Err(error),
                ..
            }) => {
                show_status(ui, StatusTone::Error, &error.to_string());
                return;
            }
            JobSlot::Lost => {
                show_status(
                    ui,
                    StatusTone::Error,
                    "Key generation stopped unexpectedly.",
                );
                return;
            }
            JobSlot::Idle | JobSlot::Running(_) => return,
        };
        if let Some(outcome) = &self.save_outcome {
            let tone = match outcome {
                SaveOutcome::Saved { .. } => StatusTone::Success,
                SaveOutcome::Failed { .. } => StatusTone::Error,
            };
            show_status(ui, tone, &outcome.describe());
        }
        let private = self.private_key(&key_pair);
        let public = self.public_key(&key_pair);
        let mut outcome = None;
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            outcome = show_key_card(ui, &private, KeySide::Private);
        });
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            outcome = show_key_card(ui, &public, KeySide::Public).or(outcome.take());
        });
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            show_section_title(ui, "Fingerprint");
            ui.add_space(8.0);
            show_value_list(ui, &[ValueRow::new("Fingerprint", &key_pair.fingerprint)]);
        });
        if outcome.is_some() {
            self.save_outcome = outcome;
        }
    }

    fn private_key(&self, key_pair: &KeyPair) -> ShownKey {
        match self.key_format {
            KeyFormat::OpenSsh => ShownKey {
                text: key_pair.private_openssh.trim_end().to_owned(),
                file_name: key_pair.algorithm.default_file_name().to_owned(),
            },
            KeyFormat::Pem => ShownKey {
                text: key_pair.private_pem.trim_end().to_owned(),
                file_name: "private-key.pem".to_owned(),
            },
        }
    }

    fn public_key(&self, key_pair: &KeyPair) -> ShownKey {
        match self.key_format {
            KeyFormat::OpenSsh => ShownKey {
                text: key_pair.public_openssh.trim_end().to_owned(),
                file_name: format!("{}.pub", key_pair.algorithm.default_file_name()),
            },
            KeyFormat::Pem => ShownKey {
                text: key_pair.public_pem.trim_end().to_owned(),
                file_name: "public-key.pem".to_owned(),
            },
        }
    }
}

impl Tool for KeyPairGenerator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.job.poll();
        // Opens with a key ready to copy; Ed25519 takes well under a millisecond.
        if matches!(self.job, JobSlot::Idle) {
            self.start_generating(ui.ctx());
        }
        let height = ui.available_height().max(MIN_BODY_HEIGHT);
        let settings_width =
            ((ui.available_width() - CARD_GAP) * SETTINGS_SHARE).max(MIN_SETTINGS_WIDTH);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui(egui::vec2(settings_width, height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("key_pair_options_pane")
                    .show(ui, |ui| {
                        ui.vertical(|ui| self.show_settings_card(ui));
                    });
            });
            ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("key_pair_keys_pane")
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = CARD_GAP;
                            self.show_key_cards(ui);
                        });
                    });
            });
        });
    }
}

/// The key as the chosen format shows it, and the file name it saves under.
struct ShownKey {
    text: String,
    file_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum KeySide {
    Private,
    Public,
}

/// One key: its title and warning pill, the text, then Copy and Download. Returns what a
/// save did, if one was asked for.
fn show_key_card(ui: &mut egui::Ui, key: &ShownKey, side: KeySide) -> Option<SaveOutcome> {
    let (title, pill, tone, copy_label, readers) = match side {
        KeySide::Private => (
            "Private key",
            "Keep secret",
            PillTone::Error,
            "Copy private key",
            Readers::OwnerOnly,
        ),
        KeySide::Public => (
            "Public key",
            "Safe to share",
            PillTone::Success,
            "Copy public key",
            Readers::Anyone,
        ),
    };
    ui.horizontal(|ui| {
        show_section_title(ui, title);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            show_tone_pill(ui, pill, tone);
        });
    });
    ui.add_space(8.0);
    show_key_text(ui, &key.text, side);
    ui.add_space(10.0);
    let mut outcome = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        show_copy_text_button(ui, copy_label, &key.text);
        let hover = match side {
            KeySide::Private => format!("Save as {}, readable only by you", key.file_name),
            KeySide::Public => format!("Save as {}", key.file_name),
        };
        if ui.button("Download").on_hover_text(hover).clicked() {
            let contents = format!("{}\n", key.text);
            outcome = save_with_dialog(
                &format!("Save {}", title.to_lowercase()),
                &key.file_name,
                None,
                contents.as_bytes(),
                readers,
            );
        }
    });
    outcome
}

/// A one-line key wraps; a block of fixed-width lines (PEM, OpenSSH private) scrolls
/// sideways instead, so its lines stay whole.
fn show_key_text(ui: &mut egui::Ui, text: &str, side: KeySide) {
    let palette = Palette::of(ui);
    let font = mono_font(KEY_FONT_SIZE, Weight::Regular);
    if !text.contains('\n') {
        let mut job = LayoutJob::simple(text.to_owned(), font, palette.text, ui.available_width());
        job.wrap.break_anywhere = true;
        ui.add(egui::Label::new(job).selectable(true));
        return;
    }
    egui::ScrollArea::horizontal()
        .id_salt(("key_pair_text", side))
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(text).font(font).color(palette.text))
                    .selectable(true)
                    .extend(),
            );
        });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyFamily {
    Rsa,
    Ec,
    Ed25519,
}

impl KeyFamily {
    const ALL: [KeyFamily; 3] = [KeyFamily::Rsa, KeyFamily::Ec, KeyFamily::Ed25519];

    const fn of(algorithm: KeyAlgorithm) -> Self {
        match algorithm {
            KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa3072 | KeyAlgorithm::Rsa4096 => KeyFamily::Rsa,
            KeyAlgorithm::EcdsaP256 | KeyAlgorithm::EcdsaP384 => KeyFamily::Ec,
            KeyAlgorithm::Ed25519 => KeyFamily::Ed25519,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            KeyFamily::Rsa => "RSA",
            KeyFamily::Ec => "EC",
            KeyFamily::Ed25519 => "Ed25519",
        }
    }

    const fn algorithms(self) -> &'static [KeyAlgorithm] {
        match self {
            KeyFamily::Rsa => &[
                KeyAlgorithm::Rsa2048,
                KeyAlgorithm::Rsa3072,
                KeyAlgorithm::Rsa4096,
            ],
            KeyFamily::Ec => &[KeyAlgorithm::EcdsaP256, KeyAlgorithm::EcdsaP384],
            KeyFamily::Ed25519 => &[KeyAlgorithm::Ed25519],
        }
    }

    /// 3072-bit RSA is the size NIST recommends past 2030.
    const fn default_algorithm(self) -> KeyAlgorithm {
        match self {
            KeyFamily::Rsa => KeyAlgorithm::Rsa3072,
            KeyFamily::Ec => KeyAlgorithm::EcdsaP256,
            KeyFamily::Ed25519 => KeyAlgorithm::Ed25519,
        }
    }
}

const fn variant_label(algorithm: KeyAlgorithm) -> &'static str {
    match algorithm {
        KeyAlgorithm::Ed25519 => "Curve25519 (fixed for Ed25519)",
        KeyAlgorithm::EcdsaP256 => "P-256",
        KeyAlgorithm::EcdsaP384 => "P-384",
        KeyAlgorithm::Rsa2048 => "2048 bits",
        KeyAlgorithm::Rsa3072 => "3072 bits",
        KeyAlgorithm::Rsa4096 => "4096 bits",
    }
}

fn describe_progress(algorithm: KeyAlgorithm) -> String {
    if algorithm.is_slow() {
        return format!(
            "Generating a {} key; finding large primes can take a few seconds…",
            algorithm.label()
        );
    }
    format!("Generating a {} key…", algorithm.label())
}

fn describe_duration(took: Duration) -> String {
    match took.as_millis() {
        0 => "Took under 1 ms.".to_owned(),
        millis => format!("Took {millis} ms."),
    }
}
