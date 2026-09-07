use super::{Period, duration, midnight, percent};
use chrono::{Local, NaiveDate, TimeZone};
use eframe::egui::{self, Color32, RichText};
use pomy_core::{HistoryQuery, Report, Session};

pub(super) const BLUE: Color32 = Color32::from_rgb(65, 145, 247);

#[derive(Clone, Copy)]
pub(super) struct Colors {
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
}

impl Colors {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                surface: Color32::from_rgb(32, 34, 38),
                border: Color32::from_rgb(54, 58, 65),
                text: Color32::from_rgb(237, 239, 243),
                muted: Color32::from_rgb(155, 161, 173),
            }
        } else {
            Self {
                surface: Color32::WHITE,
                border: Color32::from_rgb(224, 228, 235),
                text: Color32::from_rgb(38, 42, 49),
                muted: Color32::from_rgb(113, 119, 131),
            }
        }
    }

    pub fn apply(self, ui: &mut egui::Ui) {
        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.muted);
        visuals.selection.bg_fill = BLUE.gamma_multiply(0.25);
        visuals.selection.stroke = egui::Stroke::new(1.0, BLUE);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.corner_radius = 7.into();
        }
    }
}

pub(super) fn panel(
    ui: &mut egui::Ui,
    width: f32,
    colors: Colors,
    add: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(colors.surface)
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(12)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width((width - 34.0).max(1.0));
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), add);
        });
}

pub(super) fn summary(ui: &mut egui::Ui, report: &Report, sessions: usize, colors: Colors) {
    let metrics = [
        (
            "Focus time",
            duration(report.focus_ms),
            "Recorded timer time",
        ),
        ("Sessions", sessions.to_string(), "With focus in this view"),
        (
            "Focus ratio",
            percent(report.focus_percent()),
            "Of classifiable active time",
        ),
        (
            "Coverage",
            percent(report.coverage_percent()),
            "Time with known activity",
        ),
    ];
    let columns = if ui.available_width() >= 720.0 { 4 } else { 2 };
    let width = (ui.available_width() - 12.0 * (columns - 1) as f32) / columns as f32;
    for row in metrics.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for (title, value, note) in row {
                panel(ui, width, colors, |ui| {
                    ui.label(RichText::new(*title).size(12.0).color(colors.muted));
                    let response = ui.label(RichText::new(value).size(27.0).strong());
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Label,
                            true,
                            format!("{title}: {value}"),
                        )
                    });
                    ui.label(RichText::new(*note).size(11.0).color(colors.muted));
                });
            }
        });
    }
}

struct Bucket {
    label: String,
    tick: String,
    ms: u64,
}

fn buckets(
    sessions: &[Session],
    query: &HistoryQuery,
    period: Period,
    start: NaiveDate,
    end: NaiveDate,
) -> Vec<Bucket> {
    let mut result = Vec::new();
    let mut cursor = query.start_ms;
    let mut day = start;
    while cursor < query.end_ms {
        let (next, label, tick) = if period == Period::Day {
            let time = Local.timestamp_millis_opt(cursor).single().unwrap();
            // Step through real instants so a repeated or skipped DST hour is not lost.
            let next = (cursor + 3_600_000).min(query.end_ms);
            let label = if query.end_ms - query.start_ms == 86_400_000 {
                time.format("%H:%M").to_string()
            } else {
                time.format("%H:%M %:z").to_string()
            };
            (next, label, time.format("%H:%M").to_string())
        } else {
            let label = day.format("%a %d %b").to_string();
            let tick = day
                .format(if period == Period::Week { "%a" } else { "%d" })
                .to_string();
            day = day.succ_opt().unwrap().min(end);
            (midnight(day), label, tick)
        };
        let ms = HistoryQuery {
            start_ms: cursor,
            end_ms: next,
            ..query.clone()
        }
        .select(sessions)
        .iter()
        .map(|s| s.duration_ms)
        .sum();
        result.push(Bucket { label, tick, ms });
        cursor = next;
    }
    result
}

pub(super) fn trend(
    ui: &mut egui::Ui,
    sessions: &[Session],
    query: &HistoryQuery,
    period: Period,
    dates: (NaiveDate, NaiveDate),
    colors: Colors,
) {
    let buckets = buckets(sessions, query, period, dates.0, dates.1);
    panel(ui, ui.available_width(), colors, |ui| {
        ui.label(RichText::new("Focus over time").size(16.0).strong());
        ui.label(
            RichText::new(if period == Period::Day {
                "Recorded focus by hour · local time"
            } else {
                "Recorded focus by day · local time"
            })
            .size(12.0)
            .color(colors.muted),
        );
        ui.add_space(8.0);
        let bars = buckets
            .iter()
            .enumerate()
            .map(|(index, bucket)| {
                egui_plot::Bar::new(index as f64, bucket.ms as f64 / 60_000.0)
                    .name(format!("{} · {}", bucket.label, duration(bucket.ms)))
                    .width(0.65)
                    .fill(BLUE)
            })
            .collect();
        let count = buckets.len();
        egui_plot::Plot::new("focus_trend")
            .height(190.0)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_background(false)
            .show_grid([false, true])
            .include_x(-0.7)
            .include_x(count as f64 - 0.3)
            .include_y(0.0)
            .include_y(1.0)
            .set_margin_fraction(egui::vec2(0.0, 0.12))
            .x_grid_spacer(|_| {
                let step = if count <= 7 {
                    1
                } else if count <= 25 {
                    4
                } else {
                    5
                };
                (0..count)
                    .step_by(step)
                    .map(|i| egui_plot::GridMark {
                        value: i as f64,
                        step_size: step as f64,
                    })
                    .collect()
            })
            .x_axis_formatter(|mark, _| {
                buckets
                    .get(mark.value.round() as usize)
                    .map(|b| b.tick.clone())
                    .unwrap_or_default()
            })
            .y_axis_formatter(|mark, _| {
                if mark.value < 0.0 {
                    String::new()
                } else if mark.value == 0.0 {
                    "0".into()
                } else {
                    duration((mark.value * 60_000.0) as u64)
                }
            })
            .reset()
            .show(ui, |plot| {
                plot.bar_chart(
                    egui_plot::BarChart::new("Recorded focus", bars)
                        .element_formatter(Box::new(|bar, _| bar.name.clone())),
                )
            });
        if sessions.is_empty() {
            ui.label(
                RichText::new("No focus recorded for this range or these filters.")
                    .color(colors.muted),
            );
        }
        ui.collapsing("View chart data", |ui| {
            ui.small("Intervals with no recorded focus are shown as zero.");
            ui.horizontal_wrapped(|ui| {
                for bucket in &buckets {
                    ui.label(format!("{} · {}", bucket.label, duration(bucket.ms)));
                }
            });
        });
    });
}
