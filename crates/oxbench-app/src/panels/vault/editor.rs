//! Adding or editing an item, as designed: the types on the left, and on the right a form laid out
//! for the chosen type, with its environment, rotation reminder, notes, tags and custom fields.

use std::collections::HashSet;

use eframe::egui;

use super::browser::kind_glyph;
use super::clipboard::copy_secret;
use super::custom_fields::{self, CustomFields};
use super::env_table::{ENV_FORMATS, count_variables, show_env_table};
use super::note_editor::show_note_editor;
use super::setup_wizard::show_inline_strength;
use crate::backend::keypair::read_openssh_public;
use crate::backend::password::{PasswordSpec, check_strength, generate_password};
use crate::backend::qr::{
    ErrorCorrection, QrMatrix, WifiNetwork, WifiSecurity, build_wifi_payload, encode_qr,
};
use crate::backend::vault::entries::{ENVIRONMENTS, Entry, EntryKind, Field};
use crate::components::card::card_frame;
use crate::components::icon_button::{icon_label_button, primary_button, show_icon_button};
use crate::panels::saved_clips::read_clipboard_text;
use crate::style::fonts::{Weight, icon_font, mono_font, text_font};
use crate::style::icons;
use crate::style::layout::{SIDE_LIST_FROM, STACK_FIELDS_BELOW};
use crate::style::palette::Palette;

const TYPE_CARD_WIDTH: f32 = 270.0;
const CARD_GAP: f32 = 14.0;
const CELL_GAP: f32 = 14.0;
const ROW_GAP: f32 = 4.0;
const CAPTION_HEIGHT: f32 = 20.0;
/// Narrower than this, the fields of a row stack instead of sharing it.
const MIN_FIELD_WIDTH: f32 = 170.0;
const FOOTER_HEIGHT: f32 = 56.0;
const GENERATED_LENGTH: usize = 24;
const SAVE_SHORTCUT: egui::KeyboardShortcut =
    egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
const FOOTER: &str = "STORED ONLY ON THIS DEVICE · AES-256-GCM";

const ENGINES: &[&str] = &[
    "Postgres",
    "MySQL",
    "MariaDB",
    "SQL Server",
    "MongoDB",
    "Redis",
    "SQLite",
    "Other",
];
const PROVIDERS: &[&str] = &[
    "AWS",
    "Google Cloud",
    "Azure",
    "DigitalOcean",
    "Cloudflare",
    "Other",
];
const WIFI_SECURITY: &[&str] = &[
    "WPA3 Personal",
    "WPA2 Personal",
    "WPA2 / WPA3 Personal",
    "WPA3 Enterprise",
    "WEP",
    "None",
];
const WIFI_BANDS: &[&str] = &["Auto (2.4 / 5 GHz)", "2.4 GHz", "5 GHz", "6 GHz"];
/// The join code's card beside the Wi-Fi fields.
const QR_CARD_WIDTH: f32 = 190.0;
const QR_SIZE: f32 = 132.0;
/// Below this the fields beside the card would be too narrow for two to a row.
const JOIN_CODE_BESIDE_FROM: f32 = 560.0;
const YES_NO: &[&str] = &["No", "Yes"];

#[derive(Clone, Copy)]
enum Input {
    Text,
    Mono,
    Secret {
        action: SecretAction,
    },
    /// Short values as removable chips, stored comma-separated, such as an API key's scopes.
    Chips,
    /// An OpenSSH private key: masked apart from its BEGIN and END lines, with Import file.
    PrivateKey,
    /// The public key, filled in from the private key when it can be read from it.
    PublicKey,
    Multiline {
        is_mono: bool,
    },
    Choice(&'static [&'static str]),
    /// A Markdown text box with a formatting toolbar, for secure notes.
    MarkdownNote,
    /// An env file's variables as a key/value table over the stored `KEY=value` text.
    EnvVariables,
    /// The database connection string, built from the other fields.
    ConnectionString,
}

/// The button a secret input has beside its eye.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SecretAction {
    None,
    /// Fills in a random password, for passwords the user picks.
    Generate,
    /// Fills in the clipboard's text, for keys copied from a provider's dashboard.
    Paste,
}

#[derive(Clone, Copy)]
struct Cell {
    /// The name the field is stored under.
    label: &'static str,
    /// What the form calls it, when that differs from the stored name.
    caption: &'static str,
    input: Input,
    /// The share of the row's width, from 0 to 1.
    share: f32,
    is_required: bool,
    hint: &'static str,
}

const fn cell(label: &'static str, input: Input, share: f32, hint: &'static str) -> Cell {
    Cell {
        label,
        caption: label,
        input,
        share,
        is_required: false,
        hint,
    }
}

const fn required(label: &'static str, input: Input, share: f32, hint: &'static str) -> Cell {
    Cell {
        is_required: true,
        ..cell(label, input, share, hint)
    }
}

impl Cell {
    /// Shown as `caption` while stored as `label`, so renaming a field on the form leaves
    /// items saved under the old name intact.
    const fn titled(self, caption: &'static str) -> Self {
        Self { caption, ..self }
    }
}

const GENERATED_SECRET: Input = Input::Secret {
    action: SecretAction::Generate,
};
const SECRET: Input = Input::Secret {
    action: SecretAction::None,
};
const PASTED_SECRET: Input = Input::Secret {
    action: SecretAction::Paste,
};
const SSH_KEY_TYPES: &[&str] = &["ed25519", "rsa", "ecdsa"];
const KEY_TYPES: &[&str] = &[
    "Secret key",
    "Publishable key",
    "Restricted key",
    "Access token",
    "Other",
];
const MONO_LINES: Input = Input::Multiline { is_mono: true };

/// The rows of fields for each kind, below the name and above the notes.
#[expect(
    clippy::too_many_lines,
    reason = "every type's rows side by side in one table are easiest to compare"
)]
fn layout(kind: EntryKind) -> &'static [&'static [Cell]] {
    match kind {
        EntryKind::Login => {
            const {
                &[
                    &[
                        cell("Website", Input::Mono, 0.5, "https://github.com/login"),
                        required("Username", Input::Mono, 0.5, "ada@example.com"),
                    ],
                    &[required("Password", GENERATED_SECRET, 1.0, "")],
                ]
            }
        }
        EntryKind::ApiKey => {
            const {
                &[
                    &[
                        required("Service", Input::Text, 0.5, "Stripe"),
                        cell("Key type", Input::Choice(KEY_TYPES), 0.5, ""),
                    ],
                    &[required("Key", PASTED_SECRET, 1.0, "").titled("API key")],
                    &[
                        cell("Base URL", Input::Mono, 0.5, "https://api.example.com/v1"),
                        cell("Expires", Input::Mono, 0.5, "YYYY-MM-DD"),
                    ],
                    &[cell("Scopes", Input::Chips, 1.0, "Add a scope")],
                ]
            }
        }
        EntryKind::SshKey => {
            const {
                &[
                    &[
                        required("Host", Input::Mono, 0.5, "bastion.example.com"),
                        cell("Port", Input::Mono, 0.15, "22"),
                        required("User", Input::Mono, 0.35, "deploy"),
                    ],
                    &[required(
                        "Private key",
                        Input::PrivateKey,
                        1.0,
                        "-----BEGIN OPENSSH PRIVATE KEY-----",
                    )],
                    &[
                        cell("Key type", Input::Choice(SSH_KEY_TYPES), 0.5, ""),
                        cell("Passphrase", SECRET, 0.5, ""),
                    ],
                    &[cell(
                        "Public key",
                        Input::PublicKey,
                        1.0,
                        "ssh-ed25519 AAAA…",
                    )],
                ]
            }
        }
        EntryKind::Database => {
            const {
                &[
                    &[
                        cell("Engine", Input::Choice(ENGINES), 0.22, ""),
                        required("Host", Input::Mono, 0.56, "db-prod.example.internal"),
                        cell("Port", Input::Mono, 0.22, "5432"),
                    ],
                    &[
                        cell("Database", Input::Mono, 0.5, "app"),
                        required("Username", Input::Mono, 0.5, "app_rw"),
                    ],
                    &[required("Password", GENERATED_SECRET, 1.0, "")],
                    &[cell("Connection string", Input::ConnectionString, 1.0, "")],
                ]
            }
        }
        EntryKind::Cloud => {
            const {
                &[
                    &[
                        required("Provider", Input::Choice(PROVIDERS), 0.4, ""),
                        required("Account", Input::Mono, 0.3, "1234-5678-9012")
                            .titled("Account ID"),
                        cell("Region", Input::Mono, 0.3, "eu-west-1"),
                    ],
                    &[
                        cell("Console URL", Input::Mono, 0.55, "https://…"),
                        cell("IAM user", Input::Mono, 0.45, "iam-admin"),
                    ],
                    &[cell("Password", GENERATED_SECRET, 1.0, "")],
                    &[
                        cell("Access key ID", Input::Mono, 0.5, "AKIA…"),
                        required("Secret access key", SECRET, 0.5, ""),
                    ],
                ]
            }
        }
        EntryKind::EnvFile => {
            const {
                &[
                    &[
                        required("File name", Input::Mono, 0.6, ".env.staging"),
                        cell("Format", Input::Choice(ENV_FORMATS), 0.4, ""),
                    ],
                    &[required("Variables", Input::EnvVariables, 1.0, "")],
                ]
            }
        }
        EntryKind::Certificate => {
            const {
                &[
                    &[
                        required("Common name", Input::Mono, 0.5, "api.example.com"),
                        cell("Issuer", Input::Text, 0.25, "Let's Encrypt"),
                        cell("Expires", Input::Mono, 0.25, "2027-06-30"),
                    ],
                    &[cell(
                        "Certificate",
                        MONO_LINES,
                        1.0,
                        "-----BEGIN CERTIFICATE-----",
                    )],
                    &[cell(
                        "Private key",
                        SECRET_LINES,
                        1.0,
                        "-----BEGIN PRIVATE KEY-----",
                    )],
                    &[cell("Passphrase", SECRET, 0.5, "")],
                ]
            }
        }
        EntryKind::Wifi => {
            const {
                &[
                    &[
                        required("Network name", Input::Text, 0.5, "Office Floor 2")
                            .titled("Network name (SSID)"),
                        cell("Security", Input::Choice(WIFI_SECURITY), 0.5, ""),
                    ],
                    &[required("Password", GENERATED_SECRET, 1.0, "").titled("Wi-Fi password")],
                    &[
                        cell("Band", Input::Choice(WIFI_BANDS), 0.5, ""),
                        cell("Hidden network", Input::Choice(YES_NO), 0.5, ""),
                    ],
                ]
            }
        }
        EntryKind::SecureNote => {
            const {
                &[&[required(
                    "Note",
                    Input::MarkdownNote,
                    1.0,
                    "# Title\n\nWrite it in Markdown.",
                )]]
            }
        }
    }
}

/// Multi-line secrets, such as private keys: masked until shown, like single-line ones.
const SECRET_LINES: Input = Input::Multiline { is_mono: true };

fn is_secret_input(cell: &Cell, kind: EntryKind) -> bool {
    match cell.input {
        Input::Secret { .. } => true,
        Input::Multiline { .. } | Input::MarkdownNote | Input::EnvVariables => kind
            .template()
            .iter()
            .any(|(label, is_secret)| *label == cell.label && *is_secret),
        _ => false,
    }
}

fn field_cells(kind: EntryKind) -> impl Iterator<Item = &'static Cell> {
    layout(kind)
        .iter()
        .flat_map(|row| row.iter())
        .filter(|cell| !matches!(cell.input, Input::ConnectionString))
}

pub struct Draft {
    pub(super) entry: Entry,
    tag_input: String,
    is_new: bool,
    /// Secret fields shown in plain text while editing, by field index.
    revealed: HashSet<usize>,
    /// Env file values shown in plain text, by their place in the table.
    revealed_variables: HashSet<usize>,
    custom_fields: CustomFields,
    is_confirming_delete: bool,
}

pub enum EditorAction {
    Save(Entry),
    Delete(String),
    Cancel,
    /// What was copied, such as "the connection string".
    Copied(String),
}

impl Draft {
    pub fn new_entry(kind: EntryKind) -> Self {
        let now = chrono::Utc::now().timestamp();
        let mut draft = Self {
            entry: Entry::new(ulid::Ulid::generate().to_string(), kind, String::new(), now),
            tag_input: String::new(),
            is_new: true,
            revealed: HashSet::new(),
            revealed_variables: HashSet::new(),
            custom_fields: CustomFields::default(),
            is_confirming_delete: false,
        };
        draft.fill_layout_fields();
        draft
    }

    pub fn editing(entry: &Entry) -> Self {
        let mut draft = Self {
            entry: entry.clone(),
            tag_input: String::new(),
            is_new: false,
            revealed: HashSet::new(),
            revealed_variables: HashSet::new(),
            custom_fields: CustomFields::default(),
            is_confirming_delete: false,
        };
        draft.fill_layout_fields();
        draft
    }

    /// Adds any field the form shows but the entry lacks, and picks the first option of empty
    /// choices, so every cell has a field to edit.
    fn fill_layout_fields(&mut self) {
        let kind = self.entry.kind;
        for cell in field_cells(kind) {
            let index = self.field_index(cell.label).unwrap_or_else(|| {
                self.entry
                    .fields
                    .push(Field::new(cell.label, is_secret_input(cell, kind)));
                self.entry.fields.len() - 1
            });
            if let Input::Choice(options) = cell.input {
                let field = &mut self.entry.fields[index];
                if field.value.is_empty() {
                    options[0].clone_into(&mut field.value);
                }
            }
        }
    }

    fn field_index(&self, label: &str) -> Option<usize> {
        self.entry
            .fields
            .iter()
            .position(|field| field.label.eq_ignore_ascii_case(label))
    }

    /// Switches the type, keeping every field that has something typed in it.
    fn change_kind(&mut self, kind: EntryKind) {
        let choice_defaults: Vec<&str> = field_cells(self.entry.kind)
            .filter_map(|cell| match cell.input {
                Input::Choice(options) => Some(options[0]),
                _ => None,
            })
            .collect();
        self.entry.fields.retain(|field| {
            !field.value.is_empty() && !choice_defaults.contains(&field.value.as_str())
        });
        self.entry.kind = kind;
        if self.is_new {
            self.entry.rotation_days =
                Entry::new(String::new(), kind, String::new(), 0).rotation_days;
        }
        self.revealed.clear();
        self.fill_layout_fields();
    }

    /// Two fields of the item share a name, so the custom one must be renamed first.
    fn has_duplicate_labels(&self) -> bool {
        let template_labels: Vec<&str> = field_cells(self.entry.kind)
            .map(|cell| cell.label)
            .collect();
        let custom = custom_fields::custom_indices(&self.entry.fields, &template_labels);
        !custom_fields::duplicate_labels(&self.entry.fields, &custom).is_empty()
    }

    fn missing_required(&self) -> bool {
        self.entry.name.trim().is_empty()
            || field_cells(self.entry.kind)
                .filter(|cell| cell.is_required)
                .any(|cell| {
                    self.field_index(cell.label)
                        .is_none_or(|index| self.entry.fields[index].value.trim().is_empty())
                })
    }

    fn finished(&self) -> Entry {
        let mut entry = self.entry.clone();
        let trimmed_name = entry.name.trim().to_owned();
        entry.name = trimmed_name;
        let layout_labels: Vec<&str> = field_cells(entry.kind).map(|cell| cell.label).collect();
        entry.fields.retain(|field| {
            layout_labels.contains(&field.label.as_str())
                || !field.label.trim().is_empty()
                || !field.value.is_empty()
        });
        let mut tags = entry.tags.clone();
        tags.extend(parse_tags(&self.tag_input));
        tags.dedup();
        entry.tags = tags;
        let now = chrono::Utc::now().timestamp();
        entry.updated_at = now;
        if self.is_new {
            entry.created_at = now;
            entry.last_used_at = now;
        }
        entry
    }
}

/// Lower-case tags from "prod, Staging  shared".
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = text
        .split([',', ' '])
        .map(|tag| tag.trim().to_lowercase())
        .filter(|tag| !tag.is_empty())
        .collect();
    tags.dedup();
    tags
}

pub fn show_editor(ui: &mut egui::Ui, draft: &mut Draft) -> Option<EditorAction> {
    let palette = Palette::of(ui);
    let mut action = None;
    let height = ui.available_height().max(420.0);
    if ui.available_width() < SIDE_LIST_FROM {
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                card_frame(&palette).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    action = show_form(ui, draft, TypeChoice::Dropdown);
                });
            },
        );
        return action;
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CARD_GAP;
        ui.allocate_ui_with_layout(
            egui::vec2(TYPE_CARD_WIDTH, height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                card_frame(&palette).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    show_type_list(ui, draft);
                });
            },
        );
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                card_frame(&palette).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    action = show_form(ui, draft, TypeChoice::Beside);
                });
            },
        );
    });
    action
}

fn show_type_list(ui: &mut egui::Ui, draft: &mut Draft) {
    let palette = Palette::of(ui);
    ui.label(
        egui::RichText::new("Type")
            .font(text_font(14.0, Weight::Semibold))
            .color(palette.text_strong),
    );
    ui.add_space(8.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    for kind in EntryKind::ALL {
        let is_selected = draft.entry.kind == kind;
        if show_type_row(ui, kind, is_selected) && !is_selected {
            draft.change_kind(kind);
        }
    }
    ui.add_space(14.0);
    ui.add(
        egui::Label::new(
            egui::RichText::new(
                "Fields change with the type. Anything else goes in a custom field.",
            )
            .font(text_font(12.5, Weight::Regular))
            .color(palette.text_weak),
        )
        .wrap(),
    );
}

fn show_type_dropdown(ui: &mut egui::Ui, draft: &mut Draft) {
    let label = show_caption(ui, "Type", false, |_| {});
    let mut chosen = draft.entry.kind;
    egui::ComboBox::from_id_salt("vault_item_type")
        .selected_text(chosen.singular())
        .width(ui.available_width())
        .height(420.0)
        .show_ui(ui, |ui| {
            for kind in EntryKind::ALL {
                ui.selectable_value(&mut chosen, kind, kind.singular());
            }
        })
        .response
        .labelled_by(label);
    if chosen != draft.entry.kind {
        draft.change_kind(chosen);
    }
}

fn show_type_row(ui: &mut egui::Ui, kind: EntryKind, is_selected: bool) -> bool {
    let palette = Palette::of(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, kind.singular())
    });
    let painter = ui.painter();
    if is_selected {
        painter.rect(
            rect,
            10,
            palette.accent_soft,
            egui::Stroke::new(1.0, palette.accent_border),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        painter.rect_filled(rect, 10, palette.hover_tint);
    }
    let tile = egui::Rect::from_center_size(
        rect.left_center() + egui::vec2(24.0, 0.0),
        egui::vec2(28.0, 28.0),
    );
    let (tile_fill, icon_color) = if is_selected {
        (palette.accent, palette.on_accent)
    } else {
        (palette.accent_soft, palette.accent_text)
    };
    painter.rect_filled(tile, 8, tile_fill);
    painter.text(
        tile.center(),
        egui::Align2::CENTER_CENTER,
        kind_glyph(kind),
        icon_font(15.0),
        icon_color,
    );
    let weight = if is_selected {
        Weight::Semibold
    } else {
        Weight::Medium
    };
    painter.text(
        egui::pos2(tile.right() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        kind.singular(),
        text_font(14.0, weight),
        palette.text_strong,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Where the item type is picked: the card beside the form, or a dropdown at its top when
/// the page is too narrow for both.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TypeChoice {
    Beside,
    Dropdown,
}

fn show_form(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    type_choice: TypeChoice,
) -> Option<EditorAction> {
    let mut action = None;
    show_form_heading(ui, draft);
    ui.add_space(14.0);
    if type_choice == TypeChoice::Dropdown {
        show_type_dropdown(ui, draft);
        ui.add_space(ROW_GAP + 6.0);
    }
    let body_height = (ui.available_height() - FOOTER_HEIGHT).max(120.0);
    egui::ScrollArea::vertical()
        .id_salt("vault_item_form")
        .auto_shrink(false)
        .max_height(body_height)
        .min_scrolled_height(body_height)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            show_name_row(ui, draft);
            ui.add_space(ROW_GAP);
            if let Some(copied) = show_field_rows(ui, draft) {
                action = Some(EditorAction::Copied(copied));
            }
            ui.add_space(ROW_GAP);
            show_notes_and_tags(ui, draft);
            if draft.entry.kind != EntryKind::SecureNote {
                ui.add_space(ROW_GAP + 4.0);
                show_custom_fields(ui, draft);
            }
            ui.add_space(8.0);
        });
    ui.add_space(10.0);
    if let Some(footer_action) = show_footer(ui, draft) {
        action = Some(footer_action);
    }
    action
}

fn show_form_heading(ui: &mut egui::Ui, draft: &Draft) {
    let palette = Palette::of(ui);
    let title = if draft.is_new {
        format!("New {}", form_noun(draft.entry.kind))
    } else {
        format!("Edit {}", draft.entry.name.trim())
    };
    ui.horizontal(|ui| {
        let (icon_tile, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
        ui.painter().rect_filled(icon_tile, 10, palette.accent_soft);
        ui.painter().text(
            icon_tile.center(),
            egui::Align2::CENTER_CENTER,
            kind_glyph(draft.entry.kind),
            icon_font(20.0),
            palette.accent_text,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                egui::RichText::new(title)
                    .font(text_font(17.0, Weight::Bold))
                    .color(palette.text_strong),
            );
            ui.label(
                egui::RichText::new("Saved encrypted on this device when you press Save.")
                    .font(text_font(12.5, Weight::Regular))
                    .color(palette.text_weak),
            );
        });
    });
}

/// "database credentials" in "New database credentials".
const fn form_noun(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Login => "login",
        EntryKind::ApiKey => "API key",
        EntryKind::SshKey => "SSH key",
        EntryKind::Database => "database credentials",
        EntryKind::Cloud => "cloud account",
        EntryKind::EnvFile => "env file",
        EntryKind::Certificate => "certificate",
        EntryKind::Wifi => "Wi-Fi network",
        EntryKind::SecureNote => "secure note",
    }
}

/// Lays out cells side by side, each `share` of the width, and draws each with `add_cell`.
fn show_row<T>(
    ui: &mut egui::Ui,
    items: &[T],
    share_of: impl Fn(&T) -> f32,
    mut add_cell: impl FnMut(&mut egui::Ui, &T),
) {
    let spacing = ui.spacing().item_spacing;
    #[expect(clippy::cast_precision_loss, reason = "a row has a handful of fields")]
    let needed = items.len() as f32 * MIN_FIELD_WIDTH;
    if items.len() > 1 && ui.available_width() < needed {
        for (position, item) in items.iter().enumerate() {
            if position > 0 {
                ui.add_space(ROW_GAP);
            }
            ui.vertical(|ui| add_cell(ui, item));
        }
        return;
    }
    let gap_count = u8::try_from(items.len().saturating_sub(1)).unwrap_or(u8::MAX);
    let gaps = CELL_GAP * f32::from(gap_count);
    let width = ui.available_width() - gaps;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CELL_GAP;
        for item in items {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = spacing;
                ui.set_width((width * share_of(item)).floor());
                add_cell(ui, item);
            });
        }
    });
}

/// The caption over a field: its label, "required", and a note on the right. Returns the
/// label's id, so the input can be named after it for screen readers.
fn show_caption(
    ui: &mut egui::Ui,
    label: &str,
    is_required: bool,
    add_note: impl FnOnce(&mut egui::Ui),
) -> egui::Id {
    let palette = Palette::of(ui);
    // Sides makes its row as tall as an input; a caption only needs its text, so a short
    // row keeps the caption close to the input it names.
    let height = ui.spacing().interact_size.y;
    ui.spacing_mut().interact_size.y = CAPTION_HEIGHT;
    let (id, ()) = egui::Sides::new().show(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let id = ui
                .label(
                    egui::RichText::new(label)
                        .font(text_font(13.0, Weight::Semibold))
                        .color(palette.text_strong),
                )
                .id;
            if is_required {
                ui.label(
                    egui::RichText::new("required")
                        .font(text_font(11.5, Weight::Regular))
                        .color(palette.text_weak),
                );
            }
            id
        },
        add_note,
    );
    ui.spacing_mut().interact_size.y = height;
    id
}

fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(text_font(12.0, Weight::Regular))
            .color(Palette::of(ui).text_weak),
    );
}

/// The name and environment. A secure note has a title instead, and no environment.
fn show_name_row(ui: &mut egui::Ui, draft: &mut Draft) {
    // A Wi-Fi network has no dev, staging or prod, so it gets the whole row for its name.
    if draft.entry.kind == EntryKind::Wifi {
        let label = show_caption(ui, "Name", true, |_| {});
        show_text_input(
            ui,
            "vault_item_name",
            &mut draft.entry.name,
            name_hint(draft.entry.kind),
            false,
        )
        .labelled_by(label);
        return;
    }
    if draft.entry.kind == EntryKind::SecureNote {
        let label = show_caption(ui, "Title", true, |_| {});
        show_text_input(
            ui,
            "vault_item_name",
            &mut draft.entry.name,
            "Recovery codes, registrar",
            false,
        )
        .labelled_by(label);
        return;
    }
    let spacing = ui.spacing().item_spacing;
    if ui.available_width() < STACK_FIELDS_BELOW {
        let label = show_caption(ui, "Name", true, |_| {});
        show_text_input(
            ui,
            "vault_item_name",
            &mut draft.entry.name,
            name_hint(draft.entry.kind),
            false,
        )
        .labelled_by(label);
        ui.add_space(ROW_GAP);
        show_caption(ui, "Environment", false, |_| {});
        show_environment_switch(ui, &mut draft.entry.tags);
        return;
    }
    let name_width = ui.available_width() - ENVIRONMENT_SWITCH_WIDTH - CELL_GAP;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = CELL_GAP;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(name_width.floor());
            let label = show_caption(ui, "Name", true, |_| {});
            show_text_input(
                ui,
                "vault_item_name",
                &mut draft.entry.name,
                name_hint(draft.entry.kind),
                false,
            )
            .labelled_by(label);
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = spacing;
            ui.set_width(ENVIRONMENT_SWITCH_WIDTH);
            show_caption(ui, "Environment", false, |_| {});
            show_environment_switch(ui, &mut draft.entry.tags);
        });
    });
}

/// The type's rows of fields; a Wi-Fi network's sit beside the code that joins it.
fn show_field_rows(ui: &mut egui::Ui, draft: &mut Draft) -> Option<String> {
    let has_join_code = draft.entry.kind == EntryKind::Wifi;
    let can_fit_beside = ui.available_width() >= JOIN_CODE_BESIDE_FROM;
    if has_join_code && can_fit_beside {
        let spacing = ui.spacing().item_spacing;
        let fields_width = ui.available_width() - QR_CARD_WIDTH - CELL_GAP;
        return ui
            .horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = CELL_GAP;
                let copied = ui
                    .vertical(|ui| {
                        ui.spacing_mut().item_spacing = spacing;
                        ui.set_width(fields_width.floor());
                        show_rows_of_cells(ui, draft)
                    })
                    .inner;
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = spacing;
                    ui.add_space(CAPTION_HEIGHT + spacing.y);
                    show_join_code(ui, &draft.entry);
                });
                copied
            })
            .inner;
    }
    let copied = show_rows_of_cells(ui, draft);
    if has_join_code {
        ui.add_space(ROW_GAP);
        show_join_code(ui, &draft.entry);
    }
    copied
}

fn show_rows_of_cells(ui: &mut egui::Ui, draft: &mut Draft) -> Option<String> {
    let mut copied = None;
    for (position, row) in layout(draft.entry.kind).iter().enumerate() {
        if position > 0 {
            ui.add_space(ROW_GAP);
        }
        if let Some(what) = show_cells(ui, draft, row) {
            copied = Some(what);
        }
    }
    copied
}

/// The QR code phones scan to join the network, made from the fields as they are typed.
fn show_join_code(ui: &mut egui::Ui, entry: &Entry) {
    let palette = Palette::of(ui);
    let network = wifi_network(entry);
    let matrix = (!network.ssid.trim().is_empty())
        .then(|| encode_qr(&build_wifi_payload(&network), ErrorCorrection::Medium).ok())
        .flatten();
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(12)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(QR_CARD_WIDTH - 30.0);
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let (rect, response) =
                    ui.allocate_exact_size(egui::Vec2::splat(QR_SIZE), egui::Sense::hover());
                if let Some(matrix) = &matrix {
                    paint_qr(ui, rect, matrix);
                } else {
                    ui.painter().rect_filled(rect, 8, palette.tile);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Fill in the\nnetwork name",
                        text_font(12.0, Weight::Regular),
                        palette.text_faint,
                    );
                }
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Image, true, "Wi-Fi join code")
                });
                ui.label(
                    egui::RichText::new("Scan to join")
                        .font(text_font(12.0, Weight::Medium))
                        .color(palette.text_weak),
                );
            });
        });
}

/// Black modules on white whatever the theme, since that is what phone cameras read best.
fn paint_qr(ui: &egui::Ui, rect: egui::Rect, matrix: &QrMatrix) {
    let painter = ui.painter();
    painter.rect_filled(rect, 6, egui::Color32::WHITE);
    let quiet_zone = 2.0;
    #[expect(
        clippy::cast_precision_loss,
        reason = "a QR code is at most 177 modules wide"
    )]
    let modules = matrix.width as f32 + 2.0 * quiet_zone;
    let module = rect.width() / modules;
    for y in 0..matrix.width {
        for x in 0..matrix.width {
            if !matrix.is_dark(x, y) {
                continue;
            }
            #[expect(
                clippy::cast_precision_loss,
                reason = "a QR code is at most 177 modules wide"
            )]
            let (column, row) = (x as f32 + quiet_zone, y as f32 + quiet_zone);
            let min = rect.min + egui::vec2(column * module, row * module);
            // A hair of overlap so neighbouring modules don't show seams between them.
            let square = egui::Rect::from_min_size(min, egui::Vec2::splat(module + 0.3));
            painter.rect_filled(square, 0, egui::Color32::BLACK);
        }
    }
}

fn wifi_network(entry: &Entry) -> WifiNetwork {
    let security = entry.field("Security").unwrap_or_default();
    let security = if security == "None" {
        WifiSecurity::Open
    } else if security.starts_with("WEP") {
        WifiSecurity::Wep
    } else {
        WifiSecurity::Wpa
    };
    WifiNetwork {
        ssid: entry.field("Network name").unwrap_or_default().to_owned(),
        password: entry.field("Password").unwrap_or_default().to_owned(),
        security,
        is_hidden: entry.field("Hidden network") == Some("Yes"),
    }
}

fn name_hint(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Login => "GitHub",
        EntryKind::ApiKey => "Stripe, live",
        EntryKind::SshKey => "Bastion, deploy",
        EntryKind::Database => "Postgres, production",
        EntryKind::Cloud => "AWS, production",
        EntryKind::EnvFile => ".env, staging",
        EntryKind::Certificate => "api.example.com",
        EntryKind::Wifi => "Home",
        EntryKind::SecureNote => "Recovery codes, registrar",
    }
}

fn show_text_input(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    text: &mut String,
    hint: &str,
    is_mono: bool,
) -> egui::Response {
    let font = if is_mono {
        egui::TextStyle::Monospace
    } else {
        egui::TextStyle::Body
    };
    ui.add(
        egui::TextEdit::singleline(text)
            .align(egui::Align2::LEFT_CENTER)
            .id(ui.make_persistent_id(id_salt))
            .font(font)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    )
}

const SEGMENT_WIDTH: f32 = 64.0;
const SEGMENT_GAP: f32 = 2.0;
const SWITCH_INSET: u8 = 3;
/// Three segments, the gaps between them and the inset around them.
const ENVIRONMENT_SWITCH_WIDTH: f32 =
    3.0 * SEGMENT_WIDTH + 2.0 * SEGMENT_GAP + 2.0 * SWITCH_INSET as f32;

fn show_environment_switch(ui: &mut egui::Ui, tags: &mut Vec<String>) {
    let palette = Palette::of(ui);
    let current = tags
        .iter()
        .position(|tag| ENVIRONMENTS.contains(&tag.as_str()));
    egui::Frame::new()
        .fill(palette.tile)
        .corner_radius(10)
        .inner_margin(egui::Margin::same(SWITCH_INSET.cast_signed()))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = SEGMENT_GAP;
            // As tall as the Name input beside it.
            let height = ui.spacing().interact_size.y - 2.0 * f32::from(SWITCH_INSET);
            ui.spacing_mut().interact_size.y = height;
            ui.horizontal(|ui| {
                for (environment, caption) in ENVIRONMENTS.iter().zip(["Dev", "Staging", "Prod"]) {
                    let is_selected =
                        current.is_some_and(|index| tags[index].as_str() == *environment);
                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(SEGMENT_WIDTH, height),
                        egui::Sense::click(),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Button, true, is_selected, caption)
                    });
                    let fill = match (*environment, is_selected) {
                        (_, false) if response.hovered() => palette.hover_tint,
                        (_, false) => egui::Color32::TRANSPARENT,
                        ("prod", true) => palette.error,
                        ("staging", true) => palette.warning,
                        _ => palette.accent,
                    };
                    let text_color = if is_selected {
                        palette.on_accent
                    } else {
                        palette.text
                    };
                    ui.painter().rect_filled(rect, 8, fill);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        caption,
                        text_font(13.0, Weight::Medium),
                        text_color,
                    );
                    if response.clicked() {
                        tags.retain(|tag| !ENVIRONMENTS.contains(&tag.as_str()));
                        if !is_selected {
                            tags.insert(0, (*environment).to_owned());
                        }
                    }
                }
            });
        });
}

/// Returns what was copied, when the connection string's Copy is clicked.
fn show_cells(ui: &mut egui::Ui, draft: &mut Draft, row: &[Cell]) -> Option<String> {
    let mut copied = None;
    show_row(
        ui,
        row,
        |cell| cell.share,
        |ui, cell| {
            if let Some(what) = show_cell(ui, draft, cell) {
                copied = Some(what);
            }
        },
    );
    copied
}

fn show_cell(ui: &mut egui::Ui, draft: &mut Draft, cell: &Cell) -> Option<String> {
    match cell.input {
        Input::ConnectionString => show_connection_string(ui, &draft.entry),
        Input::PublicKey => {
            let index = draft.field_index(cell.label)?;
            show_public_key_cell(ui, draft, index, cell)
        }
        Input::EnvVariables => {
            let index = draft.field_index(cell.label)?;
            show_env_cell(ui, draft, index, cell)
        }
        _ => {
            let index = draft.field_index(cell.label)?;
            show_field_cell(ui, draft, index, cell);
            None
        }
    }
}

fn show_field_cell(ui: &mut egui::Ui, draft: &mut Draft, index: usize, cell: &Cell) {
    let is_secret = draft.entry.fields[index].is_secret;
    let is_revealed = draft.revealed.contains(&index);
    match cell.input {
        Input::Secret { action } => show_secret_cell(ui, draft, index, cell, action),
        Input::Multiline { is_mono } => {
            let label = show_caption(ui, cell.caption, cell.is_required, |ui| {
                if !is_secret {
                    return;
                }
                let (icon, caption) = if is_revealed {
                    (icons::EYE_SLASH, format!("Hide {}", cell.caption))
                } else {
                    (icons::EYE, format!("Show {}", cell.caption))
                };
                if show_icon_button(ui, icon, &caption).clicked() {
                    toggle(&mut draft.revealed, index);
                }
            });
            let font = if is_mono {
                egui::TextStyle::Monospace
            } else {
                egui::TextStyle::Body
            };
            ui.add(
                egui::TextEdit::multiline(&mut draft.entry.fields[index].value)
                    .id_salt(("vault_item_field", index))
                    .font(font)
                    .password(is_secret && !is_revealed)
                    .hint_text(cell.hint)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            )
            .labelled_by(label);
        }
        Input::Choice(options) => {
            let label = show_caption(ui, cell.caption, cell.is_required, |_| {});
            let field = &mut draft.entry.fields[index];
            egui::ComboBox::from_id_salt(("vault_item_choice", index))
                .selected_text(field.value.clone())
                .width(ui.available_width())
                .height(320.0)
                .show_ui(ui, |ui| {
                    for option in options {
                        ui.selectable_value(&mut field.value, (*option).to_owned(), *option);
                    }
                })
                .response
                .labelled_by(label);
        }
        Input::Chips => {
            let label = show_caption(ui, cell.caption, cell.is_required, |_| {});
            show_chip_input(
                ui,
                ("vault_item_field", index),
                &mut draft.entry.fields[index].value,
                cell.hint,
                label,
            );
        }
        Input::Text | Input::Mono => {
            let label = show_caption(ui, cell.caption, cell.is_required, |_| {});
            show_text_input(
                ui,
                ("vault_item_field", index),
                &mut draft.entry.fields[index].value,
                cell.hint,
                matches!(cell.input, Input::Mono),
            )
            .labelled_by(label);
        }
        Input::MarkdownNote => {
            let label = show_caption(ui, cell.caption, cell.is_required, |ui| {
                note(ui, "Encrypted like everything else");
            });
            show_note_editor(
                ui,
                ("vault_item_field", index),
                &mut draft.entry.fields[index].value,
                cell.hint,
            )
            .labelled_by(label);
        }
        Input::PrivateKey => show_private_key_cell(ui, draft, index, cell),
        Input::ConnectionString | Input::EnvVariables | Input::PublicKey => {}
    }
}

/// The variables table, with how many there are. Returns what was copied.
fn show_env_cell(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    index: usize,
    cell: &Cell,
) -> Option<String> {
    let format = draft
        .entry
        .field("Format")
        .unwrap_or(ENV_FORMATS[0])
        .to_owned();
    let count = count_variables(&draft.entry.fields[index].value);
    show_caption(ui, cell.caption, cell.is_required, |ui| {
        let in_file = if count == 1 {
            "1 in this file".to_owned()
        } else {
            format!("{count} in this file")
        };
        note(ui, &in_file);
    });
    show_env_table(
        ui,
        &mut draft.entry.fields[index].value,
        &format,
        &mut draft.revealed_variables,
    )
}

fn show_secret_cell(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    index: usize,
    cell: &Cell,
    action: SecretAction,
) {
    let is_revealed = draft.revealed.contains(&index);
    let label = show_caption(ui, cell.caption, cell.is_required, |ui| {
        note(ui, "Hidden by default");
    });
    let mut is_toggled = false;
    let field = &mut draft.entry.fields[index];
    let response = show_secret_input(
        ui,
        ("vault_item_field", index),
        &mut field.value,
        is_revealed,
        action,
        "",
        &mut is_toggled,
    );
    response.labelled_by(label);
    if is_toggled {
        toggle(&mut draft.revealed, index);
    }
    if action == SecretAction::Generate && !field.value.is_empty() {
        ui.add_space(2.0);
        show_inline_strength(ui, &check_strength(&field.value));
    }
}

/// The private key box: the key masked except its armour lines, with Import file and Show
/// in its corner. A readable key fills in the key type and public key below it.
fn show_private_key_cell(ui: &mut egui::Ui, draft: &mut Draft, index: usize, cell: &Cell) {
    let palette = Palette::of(ui);
    let label = show_caption(ui, cell.caption, cell.is_required, |ui| {
        note(ui, "Pasted or imported");
    });
    let is_revealed = draft.revealed.contains(&index);
    let error_id = ui.make_persistent_id(("vault_key_import_error", index));
    let mut is_toggled = false;
    let mut imported = None;
    let font = mono_font(12.5, Weight::Regular);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(9)
        .inner_margin(egui::Margin {
            left: 12,
            right: 6,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                // Room for Import file and the eye, so the key never runs under them.
                let buttons_width = 150.0;
                let width = (ui.available_width() - buttons_width).max(80.0);
                let value = &mut draft.entry.fields[index].value;
                if is_revealed || value.trim().is_empty() {
                    ui.add(
                        egui::TextEdit::multiline(value)
                            .id_salt(("vault_item_field", index))
                            .frame(egui::Frame::NONE)
                            .font(font.clone())
                            .margin(egui::Margin::symmetric(0, 6))
                            .hint_text(cell.hint)
                            .desired_rows(4)
                            .desired_width(width),
                    )
                    .labelled_by(label);
                } else {
                    let layout = egui::Layout::top_down(egui::Align::Min);
                    let preview = ui
                        .allocate_ui_with_layout(egui::vec2(width, 0.0), layout, |ui| {
                            ui.set_width(width);
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(mask_key(value))
                                        .font(font.clone())
                                        .color(palette.text),
                                )
                                .extend()
                                .sense(egui::Sense::click()),
                            )
                        })
                        .inner
                        .labelled_by(label)
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("Show the key to edit it");
                    if preview.clicked() {
                        is_toggled = true;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if ui
                        .add(icon_label_button(icons::UPLOAD_SIMPLE, "Import file"))
                        .clicked()
                    {
                        imported = Some(import_key_file());
                    }
                    let (icon, caption) = if is_revealed {
                        (icons::EYE_SLASH, format!("Hide {}", cell.caption))
                    } else {
                        (icons::EYE, format!("Show {}", cell.caption))
                    };
                    if show_icon_button(ui, icon, &caption).clicked() {
                        is_toggled = true;
                    }
                });
            });
        });
    if is_toggled {
        toggle(&mut draft.revealed, index);
    }
    match imported {
        Some(Ok(Some(key))) => {
            draft.entry.fields[index].value = key;
            ui.data_mut(|data| data.remove::<String>(error_id));
        }
        Some(Err(message)) => {
            ui.data_mut(|data| data.insert_temp(error_id, message));
        }
        Some(Ok(None)) | None => {}
    }
    if let Some(message) = ui.data(|data| data.get_temp::<String>(error_id)) {
        ui.add_space(4.0);
        ui.colored_label(palette.error, message);
    }
    fill_from_private_key(draft, index);
}

/// The key's first and last armour lines with two short lines of dots between, so the box
/// shows what kind of key it holds without showing the key or how long it is.
fn mask_key(text: &str) -> String {
    let lines: Vec<&str> = text.trim().lines().collect();
    let dots = "•".repeat(38);
    let first = lines.first().copied().unwrap_or_default();
    let last = lines.last().copied().unwrap_or_default();
    match (
        first.starts_with("-----"),
        last.starts_with("-----") && lines.len() > 1,
    ) {
        (true, true) => format!("{first}\n{dots}\n{dots}\n{last}"),
        (true, false) => format!("{first}\n{dots}\n{dots}"),
        _ => format!("{dots}\n{dots}"),
    }
}

/// Asks for a private key file and reads it. Cancelling the dialog is not an error.
fn import_key_file() -> Result<Option<String>, String> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Import a private key")
        .pick_file()
    else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("Couldn't read {}: {error}", path.display()))?;
    Ok(Some(text.trim().to_owned() + "\n"))
}

/// A readable OpenSSH private key decides the key type and the public key, so they are
/// filled in from it rather than typed.
fn fill_from_private_key(draft: &mut Draft, private_index: usize) {
    let Some(public) = read_openssh_public(&draft.entry.fields[private_index].value) else {
        return;
    };
    for (label, value) in [
        ("Public key", public.line.as_str()),
        ("Key type", public.key_type),
    ] {
        if let Some(index) = draft.field_index(label)
            && draft.entry.fields[index].value != value
        {
            value.clone_into(&mut draft.entry.fields[index].value);
        }
    }
}

/// `type start…end comment`: the key's type, the first few characters of its data and the
/// comment, which are the parts people recognise a key by.
fn shorten_public_key(line: &str) -> String {
    let mut parts = line.splitn(3, ' ');
    let (Some(type_name), Some(data)) = (parts.next(), parts.next()) else {
        return line.to_owned();
    };
    let start: String = data.chars().take(24).collect();
    let data = if data.chars().count() > 24 {
        start + "…"
    } else {
        start
    };
    match parts.next() {
        Some(comment) => format!("{type_name} {data} {comment}"),
        None => format!("{type_name} {data}"),
    }
}

/// The public key on one line with Copy. Read-only while it comes from the private key;
/// otherwise it can be pasted in.
fn show_public_key_cell(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    index: usize,
    cell: &Cell,
) -> Option<String> {
    let palette = Palette::of(ui);
    let is_derived = draft
        .field_index("Private key")
        .is_some_and(|private| read_openssh_public(&draft.entry.fields[private].value).is_some());
    let label = show_caption(ui, cell.caption, cell.is_required, |ui| {
        if is_derived {
            note(ui, "Derived from the private key");
        }
    });
    let inset_y = 3_i8;
    let inner_height = ui.spacing().interact_size.y - 2.0 * (f32::from(inset_y) + 1.0);
    let mut copied = None;
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(9)
        .inner_margin(egui::Margin {
            left: 11,
            right: 3,
            top: inset_y,
            bottom: inset_y,
        })
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = inner_height;
            let value = &mut draft.entry.fields[index].value;
            let public_key = value.trim().to_owned();
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    if is_derived {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(shorten_public_key(&public_key))
                                    .font(mono_font(12.5, Weight::Regular))
                                    .color(palette.text),
                            )
                            .truncate(),
                        )
                        .labelled_by(label);
                        return;
                    }
                    ui.add(
                        egui::TextEdit::singleline(value)
                            .id_salt(("vault_item_field", index))
                            .frame(egui::Frame::NONE)
                            .font(egui::TextStyle::Monospace)
                            .text_color(palette.text)
                            .clip_text(true)
                            .hint_text(cell.hint)
                            .min_size(egui::vec2(0.0, inner_height))
                            .align(egui::Align2::LEFT_CENTER)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label);
                },
                |ui| {
                    let can_copy = !public_key.is_empty();
                    if ui
                        .add_enabled(can_copy, icon_label_button(icons::COPY, "Copy"))
                        .clicked()
                    {
                        copy_secret(ui.ctx(), &public_key, false);
                        copied = Some("the public key".to_owned());
                    }
                },
            );
        });
    copied
}

fn toggle(set: &mut HashSet<usize>, index: usize) {
    if !set.remove(&index) {
        set.insert(index);
    }
}

/// A masked input with Show and, for passwords, Generate inside the same box.
fn show_secret_input(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    is_revealed: bool,
    action: SecretAction,
    hint: &str,
    is_toggled: &mut bool,
) -> egui::Response {
    let palette = Palette::of(ui);
    let id = ui.make_persistent_id(id_salt);
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let (stroke_width, stroke_color) = if has_focus {
        (1.5, palette.accent)
    } else {
        (1.0, palette.border)
    };
    // The frame and what's inside come to the standard input height, so this box lines up
    // with the plain inputs beside and above it, and its text starts at the same inset.
    let inset_y = 3_i8;
    // The border is drawn outside the margin, so it counts towards the height too.
    let inner_height = ui.spacing().interact_size.y - 2.0 * (f32::from(inset_y) + 1.0);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the padding is a small whole number of points"
    )]
    let inset_x = ui.spacing().button_padding.x as i8;
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(stroke_width, stroke_color))
        .corner_radius(9)
        .inner_margin(egui::Margin {
            left: inset_x - 1,
            right: 3,
            top: inset_y,
            bottom: inset_y,
        })
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = inner_height;
            let (response, filled) = egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.add(
                        egui::TextEdit::singleline(value)
                            .align(egui::Align2::LEFT_CENTER)
                            .id(id)
                            .frame(egui::Frame::NONE)
                            .font(egui::TextStyle::Monospace)
                            .password(!is_revealed)
                            .hint_text(hint)
                            .min_size(egui::vec2(0.0, inner_height))
                            .align(egui::Align2::LEFT_CENTER)
                            .desired_width(f32::INFINITY),
                    )
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let filled = show_secret_action(ui, action);
                    let (icon, caption) = if is_revealed {
                        (icons::EYE_SLASH, "Hide")
                    } else {
                        (icons::EYE, "Show")
                    };
                    if show_icon_button(ui, icon, caption).clicked() {
                        *is_toggled = true;
                    }
                    filled
                },
            );
            if let Some(filled) = filled {
                *value = filled;
            }
            response
        })
        .inner
}

/// The secret input's own button: Generate, Paste or nothing. Returns the new value when one
/// was made or pasted.
fn show_secret_action(ui: &mut egui::Ui, action: SecretAction) -> Option<String> {
    match action {
        SecretAction::None => None,
        SecretAction::Generate => {
            let is_clicked = ui
                .add(icon_label_button(icons::ARROWS_CLOCKWISE, "Generate"))
                .on_hover_text("Make a random 24-character password")
                .clicked();
            let spec = PasswordSpec {
                length: GENERATED_LENGTH,
                is_excluding_look_alikes: true,
                ..PasswordSpec::default()
            };
            is_clicked
                .then(|| generate_password(&spec, &mut rand::rng()).ok())
                .flatten()
        }
        SecretAction::Paste => {
            let error_id = ui.make_persistent_id("vault_paste_error");
            let hover = ui
                .data(|data| data.get_temp::<String>(error_id))
                .unwrap_or_else(|| "Paste the key from the clipboard".to_owned());
            let is_clicked = ui
                .add(icon_label_button(icons::COPY, "Paste"))
                .on_hover_text(hover)
                .clicked();
            if !is_clicked {
                return None;
            }
            match read_clipboard_text() {
                Ok(text) => {
                    ui.data_mut(|data| data.remove::<String>(error_id));
                    Some(text.trim().to_owned())
                }
                Err(message) => {
                    ui.data_mut(|data| data.insert_temp(error_id, message));
                    None
                }
            }
        }
    }
}

/// Values as removable chips, then a box to type more; Enter, a comma or a space adds one.
/// Stored comma-separated in `value`.
fn show_chip_input(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    hint: &str,
    label: egui::Id,
) {
    let pending_id = ui.make_persistent_id(("chip_pending", &id_salt));
    let mut pending: String = ui
        .data(|data| data.get_temp(pending_id))
        .unwrap_or_default();
    let mut chips: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|chip| !chip.is_empty())
        .map(str::to_owned)
        .collect();
    let mut is_changed = false;
    egui::Frame::new()
        .fill(ui.visuals().text_edit_bg_color())
        .stroke(ui.visuals().widgets.inactive.bg_stroke)
        .corner_radius(ui.visuals().widgets.inactive.corner_radius)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                // Chips and the box share a shorter line than a full field, so the whole box
                // comes out as tall as the inputs beside it.
                ui.spacing_mut().interact_size.y = 28.0;
                let mut removed = None;
                for (position, chip) in chips.iter().enumerate() {
                    if show_tag_chip(ui, chip).clicked() {
                        removed = Some(position);
                    }
                }
                if let Some(position) = removed {
                    chips.remove(position);
                    is_changed = true;
                }
                let input = ui
                    .add(
                        egui::TextEdit::singleline(&mut pending)
                            .id_salt(&id_salt)
                            .frame(egui::Frame::NONE)
                            .align(egui::Align2::LEFT_CENTER)
                            .hint_text(hint)
                            .desired_width(120.0),
                    )
                    .labelled_by(label);
                let is_entered =
                    input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if is_entered || pending.contains([',', ' ']) {
                    for chip in pending.split([',', ' ']).map(str::trim) {
                        if !chip.is_empty() && !chips.iter().any(|known| known == chip) {
                            chips.push(chip.to_owned());
                        }
                    }
                    pending.clear();
                    is_changed = true;
                    if is_entered {
                        input.request_focus();
                    }
                }
            });
        });
    ui.data_mut(|data| data.insert_temp(pending_id, pending));
    if is_changed {
        *value = chips.join(", ");
    }
}

/// The connection string with the password masked; Copy copies the real one.
fn show_connection_string(ui: &mut egui::Ui, entry: &Entry) -> Option<String> {
    let palette = Palette::of(ui);
    show_caption(ui, "Connection string", false, |ui| {
        note(ui, "Built from the fields above");
    });
    let mut copied = None;
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(9)
        .inner_margin(egui::Margin {
            left: 12,
            right: 6,
            top: 5,
            bottom: 5,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(shown) = entry.connection_string(true) else {
                // As tall as the row with its Copy button, so the box doesn't shrink while empty.
                let height = ui.spacing().interact_size.y;
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), height),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_height(height);
                        ui.label(
                            egui::RichText::new("Fill in the host to build it.")
                                .font(text_font(13.0, Weight::Regular))
                                .color(palette.text_faint),
                        );
                    },
                );
                return;
            };
            egui::Sides::new().shrink_left().truncate().show(
                ui,
                |ui| {
                    ui.label(
                        egui::RichText::new(shown)
                            .font(mono_font(12.5, Weight::Regular))
                            .color(palette.text),
                    );
                },
                |ui| {
                    if ui.add(icon_label_button(icons::COPY, "Copy")).clicked()
                        && let Some(real) = entry.connection_string(false)
                    {
                        copy_secret(ui.ctx(), &real, true);
                        copied = Some("the connection string".to_owned());
                    }
                },
            );
        });
    copied
}

/// A secure note is all notes, so it has only Tags here; other types have Notes beside them.
fn show_notes_and_tags(ui: &mut egui::Ui, draft: &mut Draft) {
    if draft.entry.kind == EntryKind::SecureNote {
        let label = show_caption(ui, "Tags", false, |_| {});
        show_tags_input(ui, draft, label);
        return;
    }
    let cells = [0.5_f32, 0.5];
    let mut column = 0;
    show_row(
        ui,
        &cells,
        |share| *share,
        |ui, _| {
            if column == 0 {
                let label = show_caption(ui, "Notes", false, |ui| note(ui, "Markdown supported"));
                ui.add(
                    egui::TextEdit::multiline(&mut draft.entry.notes)
                        .id_salt("vault_item_notes")
                        .hint_text("Anything worth remembering about it")
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label);
            } else {
                let label = show_caption(ui, "Tags", false, |_| {});
                show_tags_input(ui, draft, label);
            }
            column += 1;
        },
    );
}

/// The tags as removable chips, then a box to type more. The environment isn't listed here; it
/// has its own switch.
fn show_tags_input(ui: &mut egui::Ui, draft: &mut Draft, label: egui::Id) {
    let palette = Palette::of(ui);
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0, palette.border))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                // Chips and the tag box share a shorter line than a full field, so the box
                // ends up as tall as the inputs beside it.
                ui.spacing_mut().interact_size.y = 28.0;
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                let mut removed = None;
                for (index, tag) in draft.entry.tags.iter().enumerate() {
                    if ENVIRONMENTS.contains(&tag.as_str()) {
                        continue;
                    }
                    if show_tag_chip(ui, tag).clicked() {
                        removed = Some(index);
                    }
                }
                if let Some(index) = removed {
                    draft.entry.tags.remove(index);
                }
                let input = ui
                    .add(
                        egui::TextEdit::singleline(&mut draft.tag_input)
                            .align(egui::Align2::LEFT_CENTER)
                            .id_salt("vault_item_tag_input")
                            .frame(egui::Frame::NONE)
                            .hint_text("Add a tag")
                            .desired_width(72.0),
                    )
                    .labelled_by(label);
                let is_entered =
                    input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                let has_separator = draft.tag_input.contains([',', ' ']);
                if is_entered || has_separator {
                    for tag in parse_tags(&draft.tag_input) {
                        if !draft.entry.tags.contains(&tag) {
                            draft.entry.tags.push(tag);
                        }
                    }
                    draft.tag_input.clear();
                    if is_entered {
                        input.request_focus();
                    }
                }
            });
        });
}

fn show_tag_chip(ui: &mut egui::Ui, tag: &str) -> egui::Response {
    let palette = Palette::of(ui);
    let text = egui::RichText::new(format!("{tag}  ×"))
        .font(text_font(12.5, Weight::Medium))
        .color(palette.accent_text);
    ui.add(
        egui::Button::new(text)
            .fill(palette.accent_soft)
            .stroke(egui::Stroke::NONE)
            .corner_radius(20)
            .min_size(egui::vec2(0.0, 26.0)),
    )
    .on_hover_text(format!("Remove the {tag} tag"))
}

/// Fields beyond the type's own: added with + Text, + Secret, + URL or + Date.
fn show_custom_fields(ui: &mut egui::Ui, draft: &mut Draft) {
    let template_labels: Vec<&str> = field_cells(draft.entry.kind)
        .map(|cell| cell.label)
        .collect();
    custom_fields::show_custom_fields(
        ui,
        &mut draft.entry.fields,
        &template_labels,
        &mut draft.custom_fields,
    );
}

fn show_footer(ui: &mut egui::Ui, draft: &mut Draft) -> Option<EditorAction> {
    let palette = Palette::of(ui);
    let can_save = !draft.missing_required() && !draft.has_duplicate_labels();
    let mut action = None;
    if ui.input_mut(|input| input.consume_shortcut(&SAVE_SHORTCUT)) && can_save {
        action = Some(EditorAction::Save(draft.finished()));
    }
    let shortcut = ui.ctx().format_shortcut(&SAVE_SHORTCUT);
    egui::Sides::new().show(
        ui,
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                icons::icon_text(icons::LOCK_SIMPLE)
                    .size(13.0)
                    .color(palette.text_weak),
            );
            ui.label(
                egui::RichText::new(FOOTER)
                    .font(mono_font(11.0, Weight::Medium))
                    .color(palette.text_weak),
            );
        },
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let save = primary_button(ui, "Save to vault")
                .shortcut_text(egui::RichText::new(shortcut).color(palette.on_accent))
                .min_size(egui::vec2(0.0, 40.0));
            if ui
                .add_enabled(can_save, save)
                .on_disabled_hover_text("Fill in the name and the required fields first")
                .clicked()
            {
                action = Some(EditorAction::Save(draft.finished()));
            }
            if ui
                .add(egui::Button::new("Cancel").min_size(egui::vec2(0.0, 40.0)))
                .clicked()
            {
                action = Some(EditorAction::Cancel);
            }
            if draft.is_new {
                return;
            }
            let caption = if draft.is_confirming_delete {
                "Delete for good?"
            } else {
                "Delete"
            };
            let delete = egui::Button::new(egui::RichText::new(caption).color(palette.error))
                .min_size(egui::vec2(0.0, 40.0));
            if ui.add(delete).clicked() {
                if draft.is_confirming_delete {
                    action = Some(EditorAction::Delete(draft.entry.id.clone()));
                } else {
                    draft.is_confirming_delete = true;
                }
            }
        },
    );
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_split_trimmed_and_lower_cased() {
        assert_eq!(
            parse_tags(" Prod, staging  shared,"),
            ["prod", "staging", "shared"]
        );
    }

    #[test]
    fn every_kind_lays_out_its_template_fields() {
        for kind in EntryKind::ALL {
            let labels: Vec<&str> = field_cells(kind).map(|cell| cell.label).collect();
            for (label, _) in kind.template() {
                assert!(labels.contains(label), "{label} has no cell for {kind:?}");
            }
        }
    }

    #[test]
    fn switching_type_keeps_typed_values() {
        let mut draft = Draft::new_entry(EntryKind::Login);
        let username = draft.field_index("Username").unwrap();
        "ada".clone_into(&mut draft.entry.fields[username].value);
        draft.change_kind(EntryKind::Database);
        assert_eq!(draft.entry.field("Username"), Some("ada"));
        assert_eq!(draft.entry.field("Engine"), Some("Postgres"));
        assert!(draft.field_index("Website").is_none());
    }

    #[test]
    fn required_fields_must_be_filled_before_saving() {
        let mut draft = Draft::new_entry(EntryKind::Wifi);
        assert!(draft.missing_required());
        "Home".clone_into(&mut draft.entry.name);
        assert!(draft.missing_required());
        let network = draft.field_index("Network name").unwrap();
        "home-5g".clone_into(&mut draft.entry.fields[network].value);
        assert!(
            draft.missing_required(),
            "the Wi-Fi password is required too"
        );
        let password = draft.field_index("Password").unwrap();
        "correct horse".clone_into(&mut draft.entry.fields[password].value);
        assert!(!draft.missing_required());
    }
}
