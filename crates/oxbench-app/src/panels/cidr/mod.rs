//! IP / CIDR Calculator: what a network covers, splitting it into subnets, and merging lists.

mod bits;
mod merge_view;
mod split_view;

#[cfg(test)]
mod tests;

use crate::backend::CoreResult;
use crate::backend::cidr::{
    Interface, NetworkDetails, check_containment, describe_network, parse_interface,
};
use eframe::egui;

use crate::components::card::card_frame;
use crate::components::form::show_row_label;
use crate::components::pill::{PillTone, show_tone_pill};
use crate::components::section_title::show_section_title;
use crate::components::status::{StatusTone, show_status};
use crate::components::value_list::{ValueRow, show_value_list};
use crate::components::view_tabs::show_view_tabs;
use crate::panels::tool::Tool;
use crate::style::palette::Palette;
use bits::show_bits;
use merge_view::MergeView;
use split_view::SplitView;

const SAMPLE_NETWORK: &str = "192.168.1.10/24";
const NETWORK_HINT: &str = "192.168.1.10/24, 10.0.0.0 255.0.0.0 or 2001:db8::/48";
const CARD_GAP: f32 = 16.0;
const INPUT_SHARE: f32 = 0.42;
const MIN_INPUT_WIDTH: f32 = 340.0;
const FIELD_HEIGHT: f32 = 40.0;
const MASK_BAR_HEIGHT: f32 = 26.0;
const LEGEND_SWATCH: f32 = 9.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum CidrView {
    #[default]
    Info,
    Split,
    Check,
    Merge,
}

impl CidrView {
    const ALL: [CidrView; 4] = [
        CidrView::Info,
        CidrView::Split,
        CidrView::Check,
        CidrView::Merge,
    ];

    const fn label(self) -> &'static str {
        match self {
            CidrView::Info => "CIDR info",
            CidrView::Split => "Subnetting",
            CidrView::Check => "IP in range",
            CidrView::Merge => "Merge",
        }
    }
}

#[derive(Default)]
pub struct CidrCalculator {
    view: CidrView,
    network_input: String,
    check_input: String,
    split: SplitView,
    merge: MergeView,
}

impl CidrCalculator {
    /// `None` while the input is blank.
    fn parsed_interface(&self) -> Option<CoreResult<Interface>> {
        if self.network_input.trim().is_empty() {
            return None;
        }
        Some(parse_interface(&self.network_input))
    }

    fn clear_current_view(&mut self) {
        if self.view == CidrView::Merge {
            self.merge.input.clear();
            return;
        }
        self.network_input.clear();
        self.check_input.clear();
    }

    fn load_sample(&mut self) {
        if self.view == CidrView::Merge {
            self.merge.load_sample();
            return;
        }
        SAMPLE_NETWORK.clone_into(&mut self.network_input);
    }

    /// The card title, the view tabs and Load sample / Clear.
    fn show_card_top(&mut self, ui: &mut egui::Ui) {
        show_section_title(ui, "Input");
        ui.add_space(8.0);
        let options = CidrView::ALL.map(|view| (view, view.label()));
        show_view_tabs(ui, &mut self.view, &options);
    }

    fn show_sample_and_clear(&mut self, ui: &mut egui::Ui) {
        let mut is_sample_clicked = false;
        let mut is_clear_clicked = false;
        ui.horizontal(|ui| {
            is_sample_clicked = ui.button("Load sample").clicked();
            is_clear_clicked = ui.button("Clear").clicked();
        });
        if is_sample_clicked {
            self.load_sample();
        }
        if is_clear_clicked {
            self.clear_current_view();
        }
    }

    fn show_input_card(&mut self, ui: &mut egui::Ui, parsed: Option<&CoreResult<Interface>>) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            self.show_card_top(ui);
            ui.add_space(6.0);
            let label = show_row_label(ui, "IP / CIDR");
            let _ = ui
                .add_sized(
                    [ui.available_width(), FIELD_HEIGHT],
                    egui::TextEdit::singleline(&mut self.network_input)
                        .align(egui::Align2::LEFT_CENTER)
                        .id_salt("cidr_network")
                        .font(egui::TextStyle::Monospace)
                        .hint_text(NETWORK_HINT)
                        .align(egui::Align2::LEFT_CENTER),
                )
                .labelled_by(label.id);
            if let Some(Err(error)) = parsed {
                show_status(ui, StatusTone::Error, &error.to_string());
            }
            self.show_sample_and_clear(ui);
            let Some(Ok(interface)) = parsed else {
                return;
            };
            let interface = *interface;
            match self.view {
                CidrView::Split => {
                    ui.add_space(4.0);
                    self.split.show_prefix_slider(ui, interface.network);
                }
                CidrView::Check => {
                    ui.add_space(4.0);
                    self.show_check(ui, interface);
                }
                CidrView::Info | CidrView::Merge => {}
            }
            ui.add_space(6.0);
            show_mask_bits(ui, interface);
        });
    }

    fn show_check(&mut self, ui: &mut egui::Ui, interface: Interface) {
        let network = interface.network;
        let label = show_row_label(ui, "Address or network");
        let _ = ui
            .add_sized(
                [ui.available_width(), FIELD_HEIGHT],
                egui::TextEdit::singleline(&mut self.check_input)
                    .align(egui::Align2::LEFT_CENTER)
                    .id_salt("cidr_check")
                    .font(egui::TextStyle::Monospace)
                    .hint_text("An address or a network")
                    .align(egui::Align2::LEFT_CENTER),
            )
            .labelled_by(label.id);
        if self.check_input.trim().is_empty() {
            ui.weak(format!("Checks whether it falls inside {network}."));
            return;
        }
        let total = describe_network(interface).total_addresses;
        match check_containment(network, &self.check_input) {
            Ok(containment) => {
                let checked = describe_checked(containment.checked);
                let Some(offset) = containment.offset else {
                    show_status(
                        ui,
                        StatusTone::Warning,
                        &format!("{checked} isn't in {network}."),
                    );
                    return;
                };
                let text = format!("{checked} is in {network}, at address {offset} of {total}.");
                show_status(ui, StatusTone::Success, &text);
            }
            Err(error) => show_status(ui, StatusTone::Error, &error.to_string()),
        }
    }

    fn show_merge_page(&mut self, ui: &mut egui::Ui) {
        let palette = Palette::of(ui);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            self.show_card_top(ui);
            ui.add_space(8.0);
            self.show_sample_and_clear(ui);
        });
        ui.add_space(CARD_GAP);
        self.merge.show(ui);
    }
}

impl Tool for CidrCalculator {
    fn ui(&mut self, ui: &mut egui::Ui) {
        if self.view == CidrView::Merge {
            self.show_merge_page(ui);
            return;
        }
        let parsed = self.parsed_interface();
        egui::ScrollArea::vertical()
            .id_salt("cidr_page")
            .auto_shrink(false)
            .show(ui, |ui| {
                let input_width =
                    ((ui.available_width() - CARD_GAP) * INPUT_SHARE).max(MIN_INPUT_WIDTH);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = CARD_GAP;
                    ui.allocate_ui(egui::vec2(input_width, 0.0), |ui| {
                        ui.vertical(|ui| self.show_input_card(ui, parsed.as_ref()));
                    });
                    ui.vertical(|ui| show_details_card(ui, parsed.as_ref()));
                });
                let Some(Ok(interface)) = parsed else {
                    return;
                };
                let is_full = match self.view {
                    CidrView::Info => false,
                    CidrView::Split => true,
                    CidrView::Check | CidrView::Merge => return,
                };
                ui.add_space(CARD_GAP);
                self.split.show_card(ui, interface.network, is_full);
            });
    }
}

fn show_details_card(ui: &mut egui::Ui, parsed: Option<&CoreResult<Interface>>) {
    let palette = Palette::of(ui);
    card_frame(&palette).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            show_section_title(ui, "Network details");
            ui.with_layout(
                egui::Layout::right_to_left(egui::Align::Center),
                |ui| match parsed {
                    Some(Ok(_)) => {
                        show_tone_pill(ui, "Valid CIDR", PillTone::Success);
                    }
                    Some(Err(_)) => {
                        show_tone_pill(ui, "Not a network", PillTone::Error);
                    }
                    None => {}
                },
            );
        });
        ui.add_space(10.0);
        let Some(Ok(interface)) = parsed else {
            ui.weak("Enter an address with a prefix or netmask to see the network it belongs to.");
            return;
        };
        let details = describe_network(*interface);
        show_value_list(ui, &list_detail_rows(&details));
        let format_rows = list_format_rows(&details);
        ui.add_space(6.0);
        egui::CollapsingHeader::new("More formats · integer, hex")
            .id_salt("cidr_more_formats")
            .show(ui, |ui| show_value_list(ui, &format_rows));
    });
}

/// A bar split into network bits and host bits, a legend, then the bits written out.
fn show_mask_bits(ui: &mut egui::Ui, interface: Interface) {
    let palette = Palette::of(ui);
    let network = interface.network;
    let prefix_len = network.prefix_len();
    let host_bits = network.max_prefix_len() - prefix_len;
    show_row_label(ui, "Mask bits");
    let width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, MASK_BAR_HEIGHT), egui::Sense::hover());
    let split_x = rect.left() + width * f32::from(prefix_len) / f32::from(network.max_prefix_len());
    let painter = ui.painter();
    painter.rect_filled(rect, 6, palette.error_soft);
    if prefix_len > 0 {
        let network_part = egui::Rect::from_x_y_ranges(rect.left()..=split_x, rect.y_range());
        let corners = if host_bits == 0 {
            egui::CornerRadius::same(6)
        } else {
            egui::CornerRadius {
                nw: 6,
                sw: 6,
                ne: 0,
                se: 0,
            }
        };
        painter.rect_filled(network_part, corners, palette.accent);
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        show_legend_item(
            ui,
            palette.accent,
            &format!("Network ({prefix_len})"),
            palette.text_weak,
        );
        ui.add_space(10.0);
        show_legend_item(
            ui,
            palette.error,
            &format!("Host ({host_bits})"),
            palette.error,
        );
    });
    ui.add_space(4.0);
    show_bits(ui, interface);
}

fn show_legend_item(ui: &mut egui::Ui, swatch: egui::Color32, text: &str, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(LEGEND_SWATCH, LEGEND_SWATCH),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(rect, 2, swatch);
    ui.label(egui::RichText::new(text).size(12.5).color(color));
}

fn list_detail_rows(details: &NetworkDetails) -> Vec<ValueRow> {
    let interface = details.interface;
    let is_ipv4 = interface.address.is_ipv4();
    let mut rows = Vec::new();
    if interface.address != interface.network.network() {
        rows.push(ValueRow::new("Address", interface.address.to_string()));
    }
    rows.push(ValueRow::new("Network", interface.network.to_string()));
    let last_label = if is_ipv4 { "Broadcast" } else { "Last address" };
    rows.push(ValueRow::new(last_label, details.last_address.to_string()));
    if is_ipv4 {
        let range = format!("{} – {}", details.first_host, details.last_host);
        let copied = format!("{}-{}", details.first_host, details.last_host);
        rows.push(ValueRow::new("Usable range", range).copying(&copied));
    } else {
        rows.push(ValueRow::new(
            "First address",
            details.first_address.to_string(),
        ));
    }
    rows.push(ValueRow::new("Total IPs", &details.total_addresses).without_copy());
    if is_ipv4 {
        rows.push(ValueRow::new("Usable hosts", &details.usable_hosts).without_copy());
    }
    rows.push(ValueRow::new("Subnet mask", details.netmask.to_string()));
    rows.push(ValueRow::new("Wildcard mask", details.wildcard.to_string()));
    let kind = match details.class {
        Some(class) => format!("{} · Class {class}", details.kind),
        None => details.kind.to_owned(),
    };
    rows.push(ValueRow::new("Type", kind).without_copy());
    rows.push(ValueRow::new("Reverse DNS", &details.reverse_zone));
    rows
}

fn list_format_rows(details: &NetworkDetails) -> Vec<ValueRow> {
    let mut rows = Vec::new();
    if let Some(expanded) = &details.expanded {
        rows.push(ValueRow::new("Expanded", expanded));
    }
    rows.push(ValueRow::new("Integer", &details.integer));
    rows.push(ValueRow::new("Hex", &details.hex));
    rows
}

/// A bare address reads better without its single-address prefix.
fn describe_checked(checked: Interface) -> String {
    let network = checked.network;
    if network.prefix_len() == network.max_prefix_len() {
        return checked.address.to_string();
    }
    network.to_string()
}
