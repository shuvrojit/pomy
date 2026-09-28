use super::{BLUE, BoardColors};
use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::{self, Align, Align2, Color32, FontId, RichText, Stroke, StrokeKind, vec2};

const DAY_WIDTH: f32 = 42.0;
const DAY_HEIGHT: f32 = 38.0;
const GAP: f32 = 4.0;
const WIDTH: f32 = DAY_WIDTH * 7.0 + GAP * 6.0;

pub(super) fn show(
    ui: &mut egui::Ui,
    month: &mut NaiveDate,
    selected: NaiveDate,
    has_log: impl Fn(NaiveDate) -> bool,
) -> Option<NaiveDate> {
    let colors = BoardColors::new(ui.visuals().dark_mode);
    colors.apply(ui);
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    let today = Local::now().date_naive();
    let mut picked = None;
    ui.horizontal(|ui| {
        let previous = month
            .checked_sub_months(chrono::Months::new(1))
            .filter(|d| d.year() >= 1);
        if arrow(ui, "Previous month", false, previous.is_some(), &colors).clicked() {
            *month = previous.unwrap();
        }
        ui.add_sized(
            [WIDTH - 80.0, 36.0],
            egui::Label::new(
                RichText::new(month.format("%B %Y").to_string())
                    .size(17.0)
                    .strong(),
            )
            .halign(Align::Center),
        );
        let next = month
            .checked_add_months(chrono::Months::new(1))
            .filter(|d| d.year() <= 9999);
        if arrow(ui, "Next month", true, next.is_some(), &colors).clicked() {
            *month = next.unwrap();
        }
    });
    ui.add_space(8.0);
    let offset = month.weekday().num_days_from_monday();
    let cells = (offset + u32::from(month.num_days_in_month())).div_ceil(7) * 7;
    let first = *month - chrono::Duration::days(i64::from(offset));
    egui::Grid::new("log_calendar_days")
        .spacing(vec2(GAP, GAP))
        .show(ui, |ui| {
            for weekday in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
                ui.add_sized(
                    [DAY_WIDTH, 22.0],
                    egui::Label::new(RichText::new(weekday).size(11.0).color(colors.muted))
                        .halign(Align::Center),
                );
            }
            ui.end_row();
            for cell in 0..cells {
                let date = first + chrono::Duration::days(i64::from(cell));
                let available = (1..=9999).contains(&date.year());
                let logged = available && has_log(date);
                let chosen = date == selected;
                let (rect, response) = ui
                    .push_id(date, |ui| {
                        ui.add_enabled_ui(available, |ui| {
                            ui.allocate_exact_size(
                                vec2(DAY_WIDTH, DAY_HEIGHT),
                                egui::Sense::click(),
                            )
                        })
                        .inner
                    })
                    .inner;
                let focused = response.has_focus();
                let hover = super::super::motion::amount(
                    ui.ctx(),
                    response.id.with("calendar_hover"),
                    response.hovered() || focused,
                );
                let selection = super::super::motion::amount(
                    ui.ctx(),
                    response.id.with("calendar_selection"),
                    chosen,
                );
                let hover_fill = Color32::TRANSPARENT.lerp_to_gamma(colors.card, hover);
                let fill = hover_fill.lerp_to_gamma(BLUE, selection);
                if hover > 0.0 || selection > 0.0 {
                    ui.painter().rect_filled(rect, 8, fill);
                }
                if date == today || focused {
                    ui.painter().rect_stroke(
                        rect.shrink(0.7),
                        8,
                        Stroke::new(1.4, if chosen { Color32::WHITE } else { BLUE }),
                        StrokeKind::Inside,
                    );
                }
                let text = if date.month() == month.month() && available {
                    colors.text
                } else {
                    colors.muted
                }
                .lerp_to_gamma(Color32::WHITE, selection);
                ui.painter().text(
                    rect.center_top() + vec2(0.0, 16.0),
                    Align2::CENTER_CENTER,
                    date.day().to_string(),
                    FontId::proportional(13.0),
                    if available {
                        text
                    } else {
                        ui.visuals().disable(text)
                    },
                );
                if logged {
                    ui.painter().circle_filled(
                        rect.center_bottom() - vec2(0.0, 6.0),
                        2.2,
                        if chosen { Color32::WHITE } else { BLUE },
                    );
                }
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        available,
                        chosen,
                        date.to_string(),
                    )
                });
                let detail = format!(
                    "{}{}{}",
                    date.format("%A, %B %-d, %Y"),
                    if date == today { " · Today" } else { "" },
                    if logged { " · Has a log" } else { "" }
                );
                ui.ctx().accesskit_node_builder(response.id, |node| {
                    node.set_description(detail.clone())
                });
                if response
                    .on_hover_text(detail)
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    picked = Some(date);
                }
                if cell % 7 == 6 {
                    ui.end_row();
                }
            }
        });
    ui.add_space(8.0);
    ui.separator();
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(vec2(12.0, 24.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 2.5, BLUE);
        ui.label(RichText::new("Has a log").size(11.0).color(colors.muted));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let today_button = ui.add_sized([72.0, 30.0], egui::Button::new("Today"));
            today_button.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Go to today")
            });
            if today_button.clicked() {
                picked = Some(today);
            }
        });
    });
    picked
}

fn arrow(
    ui: &mut egui::Ui,
    label: &str,
    forward: bool,
    enabled: bool,
    colors: &BoardColors,
) -> egui::Response {
    let response = ui.add_enabled(
        enabled,
        egui::Button::new("")
            .min_size(vec2(36.0, 36.0))
            .frame(false),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let c = response.rect.center();
    let direction = if forward { 1.0 } else { -1.0 };
    let color = if enabled {
        colors.text
    } else {
        colors.muted.gamma_multiply(0.4)
    };
    let tip = c + vec2(direction * 2.5, 0.0);
    for y in [-5.0, 5.0] {
        ui.painter().line_segment(
            [c + vec2(-direction * 2.5, y), tip],
            Stroke::new(1.8, color),
        );
    }
    response.on_hover_text(label)
}
