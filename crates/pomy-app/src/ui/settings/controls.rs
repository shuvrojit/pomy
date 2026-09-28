use eframe::egui::{self, Color32, RichText};

pub(super) const BLUE: Color32 = Color32::from_rgb(65, 145, 247);

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub danger: Color32,
}

impl Colors {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                surface: Color32::from_rgb(32, 34, 38),
                border: Color32::from_rgb(54, 58, 65),
                text: Color32::from_rgb(237, 239, 243),
                muted: Color32::from_rgb(155, 161, 173),
                danger: Color32::from_rgb(239, 141, 124),
            }
        } else {
            Self {
                surface: Color32::WHITE,
                border: Color32::from_rgb(224, 228, 235),
                text: Color32::from_rgb(38, 42, 49),
                muted: Color32::from_rgb(113, 119, 131),
                danger: Color32::from_rgb(178, 64, 43),
            }
        }
    }

    pub fn apply(self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 6.0);
        ui.spacing_mut().interact_size.y = 30.0;
        ui.spacing_mut().button_padding = egui::vec2(12.0, 6.0);
        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.muted);
        visuals.text_edit_bg_color = Some(self.surface);
        visuals.selection.bg_fill = BLUE.gamma_multiply(0.25);
        visuals.selection.stroke = egui::Stroke::new(1.0, BLUE);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.corner_radius = 6.into();
        }
    }
}

pub(super) fn section(
    ui: &mut egui::Ui,
    title: &str,
    colors: Colors,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let heading = ui.label(RichText::new(title).size(15.0).strong());
    let body = egui::Frame::new()
        .fill(colors.surface)
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(10)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width().max(1.0));
            add(ui);
        });
    ui.add_space(14.0);
    heading.union(body.response)
}

pub(super) fn toggle(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: &str,
    detail: &str,
    colors: Colors,
) {
    let width = ui.available_width();
    let text_width = (width - 64.0).max(1.0);
    let text = ui.painter().layout(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        colors.text,
        text_width,
    );
    let description = ui.painter().layout(
        detail.to_owned(),
        egui::FontId::proportional(11.0),
        colors.muted,
        text_width,
    );
    let height = if detail.is_empty() {
        text.size().y + 16.0
    } else {
        text.size().y + description.size().y + 20.0
    };
    let (rect, mut response) =
        ui.allocate_exact_size(egui::vec2(width, height.max(36.0)), egui::Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, label)
    });
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(3.0),
            6,
            egui::Stroke::new(
                1.0,
                if response.has_focus() {
                    BLUE
                } else {
                    colors.border
                },
            ),
            egui::StrokeKind::Inside,
        );
    }
    let faded = |color| {
        if ui.is_enabled() {
            color
        } else {
            ui.visuals().disable(color)
        }
    };
    let top = if detail.is_empty() {
        rect.center().y - text.size().y / 2.0
    } else {
        rect.top() + 8.0
    };
    let detail_top = top + text.size().y + 4.0;
    ui.painter()
        .galley(egui::pos2(rect.left(), top), text, faded(colors.text));
    if !detail.is_empty() {
        ui.painter().galley(
            egui::pos2(rect.left(), detail_top),
            description,
            faded(colors.muted),
        );
    }
    let track = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 21.0, rect.center().y),
        egui::vec2(40.0, 22.0),
    );
    let switch = super::super::motion::amount(ui.ctx(), response.id.with("toggle_motion"), *value);
    let track_color = faded(colors.border.lerp_to_gamma(BLUE, switch));
    ui.painter().rect_filled(track, 11, track_color);
    let knob_x = track.left() + 11.0 + switch * 18.0;
    ui.painter().circle_filled(
        egui::pos2(knob_x, track.center().y),
        8.0,
        faded(Color32::WHITE),
    );
}

pub(super) fn number(ui: &mut egui::Ui, label: &str, value: &mut u32, max: u32, suffix: &str) {
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 100.0).max(80.0);
        let label = ui
            .allocate_ui_with_layout(
                egui::vec2(width, 30.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_size(egui::vec2(width, 30.0));
                    ui.label(label)
                },
            )
            .inner;
        ui.allocate_ui_with_layout(
            egui::vec2(90.0, 30.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                ui.set_min_size(egui::vec2(90.0, 30.0));
                ui.add(egui::DragValue::new(value).range(1..=max).suffix(suffix))
                    .labelled_by(label.id);
            },
        );
    });
}
