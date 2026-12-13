//! Splits the network into equal subnets with a longer prefix, shown as tiles.

use crate::backend::CoreResult;
use crate::backend::cidr::{
    Interface, IpNet, MAX_LISTED_SUBNETS, SplitPlan, describe_network, split_network,
};
use eframe::egui;

use crate::backend::cached::Cached;
use crate::components::card::card_frame;
use crate::components::copy_button::show_copy_button;
use crate::components::section_title::show_section_title;
use crate::components::slider::show_labelled_slider;
use crate::components::status::{StatusTone, show_status};
use crate::style::fonts::{Weight, mono_font};
use crate::style::palette::Palette;

/// A new network starts out split into four.
const DEFAULT_EXTRA_BITS: usize = 2;
const MIN_TILE_WIDTH: f32 = 220.0;
const TILE_HEIGHT: f32 = 62.0;
const TILE_GAP: f32 = 12.0;
/// The tile's inner margin and border on both sides.
const TILE_FRAME_WIDTH: f32 = 30.0;
/// The CIDR info view shows this many tiles; Subnetting lists them all.
const PREVIEW_TILES: usize = 8;
const MAX_LIST_HEIGHT: f32 = 460.0;

/// A split with the text "Copy all" copies, built once per split.
struct SplitListing {
    plan: SplitPlan,
    copy_text: String,
}

#[derive(Default)]
pub struct SplitView {
    /// `None` until a prefix is chosen, so each network starts `DEFAULT_EXTRA_BITS` longer.
    new_prefix_len: Option<usize>,
    listing: Option<Cached<(IpNet, u8), CoreResult<SplitListing>>>,
}

impl SplitView {
    fn chosen_prefix(&self, network: IpNet) -> usize {
        let current = usize::from(network.prefix_len());
        let max = usize::from(network.max_prefix_len());
        self.new_prefix_len
            .unwrap_or(current + DEFAULT_EXTRA_BITS)
            .clamp((current + 1).min(max), max)
    }

    pub fn show_prefix_slider(&mut self, ui: &mut egui::Ui, network: IpNet) {
        let current = usize::from(network.prefix_len());
        let max = usize::from(network.max_prefix_len());
        if current == max {
            return;
        }
        let mut prefix = self.chosen_prefix(network);
        let shown = format!("/{prefix}");
        if show_labelled_slider(ui, "Subnet prefix", &mut prefix, current + 1..=max, &shown)
            .changed()
        {
            self.new_prefix_len = Some(prefix);
        }
    }

    /// The subnets as tiles: the first few, or all of them when `is_full`.
    pub fn show_card(&mut self, ui: &mut egui::Ui, network: IpNet, is_full: bool) {
        let palette = Palette::of(ui);
        let max = network.max_prefix_len();
        let prefix = u8::try_from(self.chosen_prefix(network)).unwrap_or(max);
        card_frame(&palette).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if network.prefix_len() == max {
                show_section_title(ui, "Split");
                ui.add_space(6.0);
                ui.weak(format!(
                    "A /{max} network holds a single address, so it can't be split."
                ));
                return;
            }
            let listing = Cached::refresh(
                &mut self.listing,
                (network, prefix),
                |&(network, prefix)| split_network(network, prefix).map(build_listing),
            );
            let listing = match listing {
                Ok(listing) => listing,
                Err(error) => {
                    show_status(ui, StatusTone::Error, &error.to_string());
                    return;
                }
            };
            show_card_header(ui, listing, network, prefix, is_full);
            ui.add_space(12.0);
            let subnets = &listing.plan.subnets;
            if is_full {
                show_tile_grid(ui, subnets, true);
                if listing.plan.is_truncated {
                    ui.add_space(6.0);
                    ui.weak(format!("Showing the first {MAX_LISTED_SUBNETS}."));
                }
                return;
            }
            let shown = subnets.len().min(PREVIEW_TILES);
            show_tile_grid(ui, &subnets[..shown], false);
            if listing.plan.is_truncated || subnets.len() > shown {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Open Subnetting to see them all and pick another size.")
                        .size(12.0)
                        .color(palette.text_faint),
                );
            }
        });
    }
}

fn build_listing(plan: SplitPlan) -> SplitListing {
    let copy_text = plan
        .subnets
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    SplitListing { plan, copy_text }
}

fn show_card_header(
    ui: &mut egui::Ui,
    listing: &SplitListing,
    network: IpNet,
    prefix: u8,
    is_full: bool,
) {
    let palette = Palette::of(ui);
    let plan = &listing.plan;
    let each = plan
        .subnets
        .first()
        .filter(|_| network.addr().is_ipv4())
        .map_or_else(
            || format!("{} addresses each", plan.addresses_each),
            |first| {
                let usable = describe_network(subnet_interface(*first)).usable_hosts;
                format!("{usable} hosts each")
            },
        );
    let summary = format!("{} subnets · {each}", plan.subnet_count);
    ui.horizontal(|ui| {
        show_section_title(ui, &format!("Split into /{prefix}"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if is_full {
                let response = show_copy_button(ui, "Copy all", &listing.copy_text);
                if plan.is_truncated {
                    response.on_hover_text(format!("Copies the first {MAX_LISTED_SUBNETS}"));
                }
            }
            ui.label(
                egui::RichText::new(summary)
                    .size(12.5)
                    .color(palette.text_weak),
            );
        });
    });
}

/// Rows of equal tiles; only the rows in view are laid out when `is_scrolling`.
fn show_tile_grid(ui: &mut egui::Ui, subnets: &[IpNet], is_scrolling: bool) {
    let width = ui.available_width();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small positive column count"
    )]
    let columns = (((width + TILE_GAP) / (MIN_TILE_WIDTH + TILE_GAP)).floor() as usize).max(1);
    let column_count = f32::from(u16::try_from(columns).unwrap_or(1));
    let tile_width = (width - TILE_GAP * (column_count - 1.0)) / column_count;
    let row_count = subnets.len().div_ceil(columns);
    let show_row = |ui: &mut egui::Ui, row: usize| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TILE_GAP;
            for subnet in subnets.iter().skip(row * columns).take(columns) {
                show_tile(ui, *subnet, tile_width);
            }
        });
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = TILE_GAP;
        if !is_scrolling {
            for row in 0..row_count {
                show_row(ui, row);
            }
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("cidr_subnets")
            .max_height(MAX_LIST_HEIGHT)
            .auto_shrink([false, true])
            .show_rows(ui, TILE_HEIGHT, row_count, |ui, rows| {
                for row in rows {
                    show_row(ui, row);
                }
            });
    });
}

fn show_tile(ui: &mut egui::Ui, subnet: IpNet, width: f32) {
    let palette = Palette::of(ui);
    let details = describe_network(subnet_interface(subnet));
    let range = if subnet.addr().is_ipv4() {
        format!("{} – {}", details.first_host, details.last_host)
    } else {
        format!("{} – {}", details.first_address, details.last_address)
    };
    let tile_size = egui::vec2(width, TILE_HEIGHT);
    ui.allocate_ui_with_layout(tile_size, egui::Layout::top_down(egui::Align::Min), |ui| {
        egui::Frame::default()
            .fill(palette.surface)
            .stroke(egui::Stroke::new(1.0, palette.border))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                ui.set_width(width - TILE_FRAME_WIDTH);
                ui.set_min_height(TILE_HEIGHT - 22.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(subnet.to_string())
                            .font(mono_font(14.0, Weight::Semibold))
                            .color(palette.text_strong),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(range)
                            .size(12.0)
                            .color(palette.text_weak),
                    )
                    .truncate(),
                );
            });
    });
}

fn subnet_interface(subnet: IpNet) -> Interface {
    Interface {
        address: subnet.network(),
        network: subnet,
    }
}
