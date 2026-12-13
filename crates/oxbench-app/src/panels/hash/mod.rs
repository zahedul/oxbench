//! Hash Generator: text or a file on the left; every algorithm's digest on the right, with a
//! box to compare against a published checksum.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::backend::CoreResult;
use crate::backend::hash::{
    DigestEncoding, HashAlgorithm, HashOutput, KeyEncoding, decode_key, encode_digest, hash_all,
    hash_file, hmac_all, matches_digest,
};
use eframe::egui;

use crate::backend::cached::Cached;
use crate::backend::tasks::JobSlot;
use crate::components::card::card_frame;
use crate::components::chip::{show_chip, show_switch};
use crate::components::copy_button::show_copy_text_button;
use crate::components::form::show_row_label;
use crate::components::icon_button::icon_label_button;
use crate::components::input_row::show_input_row;
use crate::components::pill::show_state_pill;
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::tool_header::show_tool_header;
use crate::components::value_list::{ValueRow, show_value_list};
use crate::components::view_tabs::{show_small_tabs, show_view_tabs};
use crate::panels::tool::Tool;
use crate::style::fonts::{Weight, mono_font};
use crate::style::icons;
use crate::style::palette::Palette;

const TEXT_EDITOR_ROWS: usize = 6;
const CARD_GAP: f32 = 16.0;
const DIGEST_NAME_WIDTH: f32 = 76.0;
const DIGEST_ROW_PADDING: f32 = 6.0;
const PROGRESS_REFRESH: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Source {
    #[default]
    Text,
    File,
}

/// The text, and the HMAC key with its encoding when HMAC is on.
type TextKey = (String, Option<(String, KeyEncoding)>);
type DigestResult = CoreResult<Vec<HashOutput>>;

struct FileHash {
    path: PathBuf,
    size: Option<u64>,
    bytes_read: Arc<AtomicU64>,
    job: JobSlot<DigestResult>,
}

#[derive(Default)]
pub struct HashGenerator {
    source: Source,
    text_input: String,
    is_hmac: bool,
    hmac_key: String,
    key_encoding: KeyEncoding,
    encoding: DigestEncoding,
    /// The algorithm shown large; `None` means SHA-256.
    featured: Option<HashAlgorithm>,
    expected_input: String,
    text_digests: Option<Cached<TextKey, DigestResult>>,
    file: Option<FileHash>,
}

impl HashGenerator {
    fn refresh_text_digests(&mut self) {
        let hmac = self
            .is_hmac
            .then(|| (self.hmac_key.clone(), self.key_encoding));
        let key = (self.text_input.clone(), hmac);
        Cached::refresh(&mut self.text_digests, key, |(text, hmac)| match hmac {
            Some((key_text, encoding)) => {
                decode_key(key_text, *encoding).map(|key| hmac_all(&key, text.as_bytes()))
            }
            None => Ok(hash_all(text.as_bytes())),
        });
    }

    fn start_file_hash(&mut self, ctx: &egui::Context, path: PathBuf) {
        let size = std::fs::metadata(&path).ok().map(|metadata| metadata.len());
        let bytes_read = Arc::new(AtomicU64::new(0));
        let mut job = JobSlot::default();
        let worker_path = path.clone();
        let worker_progress = Arc::clone(&bytes_read);
        job.start(ctx, move || {
            hash_file(&worker_path, |read| {
                worker_progress.store(read, Ordering::Relaxed);
            })
        });
        self.source = Source::File;
        self.file = Some(FileHash {
            path,
            size,
            bytes_read,
            job,
        });
    }

    fn take_dropped_file(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
        });
        if let Some(path) = dropped {
            self.start_file_hash(ctx, path);
        }
    }

    fn current_digests(&self) -> Option<&DigestResult> {
        match self.source {
            Source::Text => self.text_digests.as_ref().map(|cached| &cached.value),
            Source::File => self.file.as_ref()?.job.finished(),
        }
    }

    fn clear(&mut self) {
        self.text_input.clear();
        self.hmac_key.clear();
        self.expected_input.clear();
        self.file = None;
    }

    fn show_header(&mut self, ui: &mut egui::Ui) {
        let mut is_clear_clicked = false;
        show_tool_header(
            ui,
            |ui| {
                show_view_tabs(
                    ui,
                    &mut self.source,
                    &[(Source::Text, "Text"), (Source::File, "File")],
                );
            },
            |ui| {
                is_clear_clicked = ui.add(icon_label_button(icons::ERASER, "Clear")).clicked();
            },
        );
        if is_clear_clicked {
            self.clear();
        }
    }

    fn show_input_card(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            match self.source {
                Source::Text => self.show_text_input(ui),
                Source::File => self.show_file_input(ui),
            }
            ui.add_space(10.0);
            self.show_algorithm_chips(ui);
            if self.source == Source::Text {
                ui.add_space(10.0);
                self.show_hmac(ui);
            }
        });
    }

    fn show_text_input(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        show_row_label(ui, "Text");
        ui.add(
            egui::TextEdit::multiline(&mut self.text_input)
                .id_salt("hash_text")
                .code_editor()
                .hint_text("Type or paste text to hash")
                .desired_width(f32::INFINITY)
                .desired_rows(TEXT_EDITOR_ROWS),
        );
        let byte_count = self.text_input.len();
        ui.label(
            egui::RichText::new(format!("{} · UTF-8", describe_byte_count(byte_count)))
                .size(12.0)
                .color(palette.text_faint),
        );
    }

    fn show_algorithm_chips(&mut self, ui: &mut egui::Ui) {
        let Some(Ok(digests)) = self.current_digests() else {
            return;
        };
        let algorithms: Vec<HashAlgorithm> =
            digests.iter().map(|digest| digest.algorithm).collect();
        let featured = featured_algorithm(self.featured, &algorithms);
        show_row_label(ui, "Algorithm");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            for algorithm in algorithms {
                if show_chip(ui, algorithm.label(), algorithm == featured).clicked() {
                    self.featured = Some(algorithm);
                }
            }
        });
    }

    fn show_hmac(&mut self, ui: &mut egui::Ui) {
        show_switch(ui, &mut self.is_hmac, "HMAC with secret key");
        if !self.is_hmac {
            return;
        }
        ui.add_space(4.0);
        let key_input = egui::TextEdit::singleline(&mut self.hmac_key)
            .align(egui::Align2::LEFT_CENTER)
            .id_salt("hash_hmac_key")
            .font(egui::TextStyle::Monospace)
            .hint_text("Secret key");
        show_input_row(ui, key_input, |ui| {
            let combo = egui::ComboBox::from_id_salt("hash_key_encoding")
                .selected_text(self.key_encoding.label())
                .show_ui(ui, |ui| {
                    for encoding in KeyEncoding::ALL {
                        ui.selectable_value(&mut self.key_encoding, encoding, encoding.label());
                    }
                });
            // Added after the dropdown because the row runs right to left.
            let label = ui.weak("Format");
            let _ = combo.response.labelled_by(label.id);
        });
        if let Some(Err(error)) = self.current_digests() {
            ui.add_space(4.0);
            show_status(ui, StatusTone::Error, &error.to_string());
        }
    }

    fn show_digest_card(&mut self, ui: &mut egui::Ui, matched: Option<HashAlgorithm>) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                show_section_title(ui, "Digest");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let options = DigestEncoding::ALL.map(|encoding| (encoding, encoding.label()));
                    // Right to left, so the first option ends up last; reverse to keep their order.
                    let mut reversed = options;
                    reversed.reverse();
                    show_small_tabs(ui, &mut self.encoding, &reversed);
                });
            });
            ui.add_space(10.0);
            let Some(Ok(digests)) = self.current_digests() else {
                ui.weak(self.describe_missing_digests());
                return;
            };
            let algorithms: Vec<HashAlgorithm> =
                digests.iter().map(|digest| digest.algorithm).collect();
            let featured = featured_algorithm(self.featured, &algorithms);
            let rows: Vec<DigestRow> = digests
                .iter()
                .map(|digest| DigestRow {
                    algorithm: digest.algorithm,
                    name: self.describe_digest_name(digest.algorithm, matched),
                    value: encode_digest(&digest.bytes, self.encoding),
                })
                .collect();
            for row in rows.iter().filter(|row| row.algorithm == featured) {
                show_featured_digest(ui, row);
            }
            ui.add_space(8.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in rows.iter().filter(|row| row.algorithm != featured) {
                    show_digest_row(ui, row);
                }
            });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(
                    "MD5 and SHA-1 are fine for checksums, but not for passwords or signatures.",
                )
                .size(12.0)
                .color(palette.text_faint),
            );
        });
    }

    fn show_compare_card(&mut self, ui: &mut egui::Ui, matched: Option<HashAlgorithm>) {
        let palette = Palette::of(ui);
        let has_expected = !self.expected_input.trim().is_empty();
        let has_digests = matches!(self.current_digests(), Some(Ok(_)));
        let verdict = match matched {
            Some(algorithm) => format!("Matches {}", self.describe_algorithm(algorithm)),
            None => "Matches none of these digests".to_owned(),
        };
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            show_row_label(ui, "Compare with a known hash");
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if has_expected && has_digests {
                        show_state_pill(ui, &verdict, matched.is_some());
                        ui.add_space(6.0);
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.expected_input)
                            .align(egui::Align2::LEFT_CENTER)
                            .id_salt("hash_expected")
                            .font(egui::TextStyle::Monospace)
                            .hint_text("Paste a checksum to compare")
                            .desired_width(f32::INFINITY),
                    );
                });
            });
        });
    }

    fn describe_digest_name(
        &self,
        algorithm: HashAlgorithm,
        matched: Option<HashAlgorithm>,
    ) -> String {
        let mut name = self.describe_algorithm(algorithm);
        if matched == Some(algorithm) {
            name.push_str(" · match");
        }
        name
    }

    fn show_file_input(&mut self, ui: &mut egui::Ui) {
        show_row_label(ui, "File");
        let is_hovering_files = ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
        if is_hovering_files {
            show_status(ui, StatusTone::Neutral, "Drop to hash this file.");
        } else {
            ui.weak("Drop a file anywhere on this window, or choose one.");
        }
        ui.add_space(6.0);
        let is_open_clicked = ui
            .add(icon_label_button(icons::FOLDER_OPEN, "Open file…"))
            .clicked();
        if is_open_clicked
            && let Some(path) = rfd::FileDialog::new()
                .set_title("Choose a file to hash")
                .pick_file()
        {
            self.start_file_hash(ui.ctx(), path);
        }
        let Some(file) = &self.file else {
            return;
        };
        ui.add_space(10.0);
        show_file_details(ui, file);
    }

    fn describe_missing_digests(&self) -> &'static str {
        if self.source == Source::Text {
            return "Fix the key to see the digests.";
        }
        match self.file.as_ref().map(|file| &file.job) {
            Some(JobSlot::Running(_)) => "Hashing the file…",
            Some(JobSlot::Finished(Err(_)) | JobSlot::Lost) => "The file could not be hashed.",
            Some(JobSlot::Idle | JobSlot::Finished(Ok(_))) | None => {
                "Choose a file to see its digests."
            }
        }
    }

    fn describe_algorithm(&self, algorithm: HashAlgorithm) -> String {
        let is_hmac = self.source == Source::Text && self.is_hmac;
        if is_hmac {
            return format!("HMAC-{}", algorithm.label());
        }
        algorithm.label().to_owned()
    }
}

impl Tool for HashGenerator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.take_dropped_file(ui.ctx());
        if let Some(file) = &mut self.file {
            file.job.poll();
            if file.job.is_running() {
                ui.ctx().request_repaint_after(PROGRESS_REFRESH);
            }
        }
        if self.source == Source::Text {
            self.refresh_text_digests();
        }
        self.show_header(ui);
        let matched = self.current_digests().and_then(|digests| match digests {
            Ok(digests) => find_match(&self.expected_input, digests),
            Err(_) => None,
        });
        egui::ScrollArea::vertical()
            .id_salt("hash_page")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                ui.columns(2, |columns| {
                    columns[0].spacing_mut().item_spacing.y = CARD_GAP;
                    self.show_input_card(&mut columns[0]);
                    self.show_compare_card(&mut columns[0], matched);
                    self.show_digest_card(&mut columns[1], matched);
                });
            });
    }
}

/// One algorithm's digest, ready to show.
struct DigestRow {
    algorithm: HashAlgorithm,
    name: String,
    value: String,
}

/// The chosen algorithm, or SHA-256 when nothing is chosen or the choice isn't available.
fn featured_algorithm(chosen: Option<HashAlgorithm>, available: &[HashAlgorithm]) -> HashAlgorithm {
    let wanted = chosen.unwrap_or(HashAlgorithm::Sha256);
    if available.contains(&wanted) || available.is_empty() {
        return wanted;
    }
    available[0]
}

fn show_featured_digest(ui: &mut egui::Ui, row: &DigestRow) {
    let palette = Palette::of(ui);
    egui::Frame::default()
        .fill(palette.accent_soft.gamma_multiply(0.5))
        .stroke(egui::Stroke::new(1.0, palette.accent_border))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&row.name)
                        .font(mono_font(12.0, Weight::Semibold))
                        .color(palette.accent_text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    show_copy_text_button(ui, &format!("Copy {}", row.name), &row.value);
                });
            });
            ui.add(
                egui::Label::new(
                    egui::RichText::new(&row.value)
                        .font(mono_font(13.0, Weight::Medium))
                        .color(palette.text),
                )
                .wrap_mode(egui::TextWrapMode::Wrap),
            );
        });
}

fn show_digest_row(ui: &mut egui::Ui, row: &DigestRow) {
    let palette = Palette::of(ui);
    let top = ui.cursor().top();
    ui.painter().hline(
        ui.max_rect().x_range(),
        top,
        egui::Stroke::new(1.0, palette.divider),
    );
    ui.add_space(DIGEST_ROW_PADDING);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(DIGEST_NAME_WIDTH, 28.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(DIGEST_NAME_WIDTH);
                ui.label(
                    egui::RichText::new(&row.name)
                        .font(mono_font(12.0, Weight::Semibold))
                        .color(palette.text_weak),
                );
            },
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            show_copy_text_button(ui, &format!("Copy {}", row.name), &row.value);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&row.value)
                            .font(mono_font(12.5, Weight::Regular))
                            .color(palette.text),
                    )
                    .truncate(),
                )
                .on_hover_text(&row.value);
            });
        });
    });
    ui.add_space(DIGEST_ROW_PADDING);
}

fn show_file_details(ui: &mut egui::Ui, file: &FileHash) {
    let size_text = file
        .size
        .map_or_else(|| "Unknown".to_owned(), describe_byte_count);
    let rows = [
        ValueRow::new("Name", describe_file_name(&file.path)),
        ValueRow::new("Size", size_text),
    ];
    show_value_list(ui, &rows);
    ui.add_space(6.0);
    match &file.job {
        JobSlot::Running(_) => {
            let read = file.bytes_read.load(Ordering::Relaxed);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(describe_progress(read, file.size));
            });
        }
        JobSlot::Finished(Ok(_)) => show_status(ui, StatusTone::Success, "Hashed."),
        JobSlot::Finished(Err(error)) => show_status(ui, StatusTone::Error, &error.to_string()),
        JobSlot::Lost => show_status(ui, StatusTone::Error, "Hashing stopped unexpectedly."),
        JobSlot::Idle => {}
    }
}

fn find_match(expected: &str, digests: &[HashOutput]) -> Option<HashAlgorithm> {
    digests
        .iter()
        .find(|digest| matches_digest(expected, &digest.bytes))
        .map(|digest| digest.algorithm)
}

fn describe_file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[allow(
    clippy::cast_precision_loss,
    reason = "shown to one decimal; precision loss starts beyond 2^53 bytes"
)]
fn describe_byte_count(bytes: impl TryInto<u64>) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    let bytes: u64 = bytes.try_into().unwrap_or(u64::MAX);
    if bytes < 1024 {
        let noun = if bytes == 1 { "byte" } else { "bytes" };
        return format!("{bytes} {noun}");
    }
    let mut value = bytes as f64;
    let mut unit = UNITS[0];
    for candidate in UNITS {
        value /= 1024.0;
        unit = candidate;
        if value < 1024.0 {
            break;
        }
    }
    format!("{value:.1} {unit}")
}

fn describe_progress(read: u64, size: Option<u64>) -> String {
    match size {
        Some(total) if total > 0 => {
            let percent = read.saturating_mul(100) / total;
            format!("Hashing… {percent}%")
        }
        _ => format!("Hashing… {}", describe_byte_count(read)),
    }
}
