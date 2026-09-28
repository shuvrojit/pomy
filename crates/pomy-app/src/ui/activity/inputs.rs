use eframe::egui::{self, Color32, RichText};

/// Keep Activity's editable fields distinct from the surrounding cards and labels.
pub(super) fn text(
    ui: &mut egui::Ui,
    value: &mut String,
    id: &str,
    hint: &str,
    width: f32,
) -> egui::Response {
    ui.scope(|ui| {
        let dark = ui.visuals().dark_mode;
        let (fill, border, hover, muted) = if dark {
            (
                Color32::from_rgb(41, 44, 49),
                Color32::from_rgb(75, 81, 92),
                Color32::from_rgb(121, 134, 153),
                Color32::from_rgb(164, 173, 186),
            )
        } else {
            (
                Color32::from_rgb(247, 249, 252),
                Color32::from_rgb(184, 194, 209),
                Color32::from_rgb(117, 136, 162),
                Color32::from_rgb(103, 116, 135),
            )
        };
        let visuals = ui.visuals_mut();
        visuals.text_edit_bg_color = Some(fill);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, border);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, hover);
        visuals.selection.stroke = egui::Stroke::new(1.5, super::history::charts::BLUE);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.corner_radius = 8.into();
        }
        ui.add(
            egui::TextEdit::singleline(value)
                .id_salt(id)
                .hint_text(RichText::new(hint).color(muted))
                .font(egui::FontId::proportional(14.0))
                .desired_width(width)
                .min_size(egui::vec2(0.0, 42.0))
                .margin(egui::vec2(12.0, 10.0)),
        )
    })
    .inner
}
