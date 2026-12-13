use eframe::egui;

use crate::components::icon_button::show_icon_button;
use crate::style::icons;

/// A single-line input that fills the row after `add_trailing` places its controls on the
/// right. Controls go right to left, so add the rightmost first.
pub fn show_input_row<R>(
    ui: &mut egui::Ui,
    input: egui::TextEdit<'_>,
    add_trailing: impl FnOnce(&mut egui::Ui) -> R,
) -> (egui::Response, R) {
    // A fixed height: a right-to-left layout would otherwise take all the height it is given.
    let row_size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        row_size,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            let trailing = add_trailing(ui);
            // As tall as the buttons beside it, with the text centred rather than at the top.
            let response = ui.add(
                input
                    .desired_width(ui.available_width())
                    .min_size(egui::vec2(0.0, row_size.y))
                    .align(egui::Align2::LEFT_CENTER),
            );
            (response, trailing)
        },
    )
    .inner
}

/// A password input with the show/hide eye inside its box, drawn with the same fill, border and
/// focus ring as a plain text input.
pub fn show_secret_field(
    ui: &mut egui::Ui,
    id_salt: &str,
    text: &mut String,
    hint: &str,
    is_revealed: &mut bool,
) -> egui::Response {
    let id = ui.make_persistent_id(id_salt);
    let visuals = ui.visuals().clone();
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let stroke = if has_focus {
        visuals.selection.stroke
    } else {
        visuals.widgets.inactive.bg_stroke
    };
    let height = ui.spacing().interact_size.y;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the padding is a few points"
    )]
    let text_inset = ui.spacing().button_padding.x as i8;
    let (response, is_toggled) = egui::Frame::new()
        .fill(visuals.text_edit_bg_color())
        .stroke(stroke)
        .corner_radius(visuals.widgets.inactive.corner_radius)
        .inner_margin(egui::Margin {
            left: 0,
            right: 4,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            show_input_row(
                ui,
                egui::TextEdit::singleline(text)
                    .align(egui::Align2::LEFT_CENTER)
                    .id(id)
                    // A frameless input takes its margin from the frame, not `margin`.
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                        left: text_inset,
                        ..egui::Margin::ZERO
                    }))
                    .font(egui::TextStyle::Monospace)
                    .hint_text(hint)
                    .password(!*is_revealed)
                    .min_size(egui::vec2(0.0, height)),
                |ui| {
                    let (icon, label) = if *is_revealed {
                        (icons::EYE_SLASH, "Hide password")
                    } else {
                        (icons::EYE, "Show password")
                    };
                    show_icon_button(ui, icon, label).clicked()
                },
            )
        })
        .inner;
    if is_toggled {
        *is_revealed = !*is_revealed;
    }
    response
}
