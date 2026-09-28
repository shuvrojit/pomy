use super::{Period, duration, midnight, percent};
use chrono::{Local, NaiveDate, TimeZone};
use eframe::egui::{self, Color32, RichText};
use pomy_core::{Activity, HistoryQuery, Report, Session};
use std::collections::BTreeMap;

pub(in crate::ui) const BLUE: Color32 = Color32::from_rgb(65, 145, 247);

#[derive(Clone, Copy)]
pub(in crate::ui) struct Colors {
    pub(in crate::ui) surface: Color32,
    pub(in crate::ui) border: Color32,
    pub(in crate::ui) text: Color32,
    pub(in crate::ui) muted: Color32,
}

impl Colors {
    pub(in crate::ui) fn new(dark: bool) -> Self {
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

    pub(in crate::ui) fn apply(self, ui: &mut egui::Ui) {
        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(self.text);
        visuals.weak_text_color = Some(self.muted);
        visuals.widgets.noninteractive.fg_stroke.color = self.muted;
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

pub(in crate::ui) fn panel(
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
            "Timer and manual entries",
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
        let peak = buckets
            .iter()
            .map(|b| b.ms as f64 / 60_000.0)
            .fold(1.0, f64::max);
        let magnitude = 10_f64.powf((peak / 4.0).log10().floor());
        let y_step = [1.0, 2.0, 2.5, 5.0, 10.0]
            .into_iter()
            .map(|factor| factor * magnitude)
            .find(|step| *step >= peak / 4.0)
            .unwrap();
        egui_plot::Plot::new("focus_trend")
            .height(160.0)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_scroll(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .allow_axis_zoom_drag(false)
            .show_background(false)
            .show_grid([false, true])
            .grid_color(colors.border)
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
            // Keep a few readable ticks even when the default log grid would
            // hide every nonzero label in a compact weekly/monthly chart.
            .y_grid_spacer(|input| {
                (0..=(input.bounds.1 / y_step).floor().max(0.0) as usize)
                    .map(|i| egui_plot::GridMark {
                        value: i as f64 * y_step,
                        step_size: y_step,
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
        egui::CollapsingHeader::new("Chart data")
            .id_salt("analytics_chart_data")
            .default_open(true)
            .show(ui, |ui| {
                ui.small("Intervals with no recorded focus are shown as zero.");
                ui.horizontal_wrapped(|ui| {
                    for bucket in &buckets {
                        ui.label(format!("{} · {}", bucket.label, duration(bucket.ms)));
                    }
                });
            });
    });
}

pub(super) fn activity(
    ui: &mut egui::Ui,
    sessions: &[Session],
    report: &Report,
    colors: Colors,
) -> Option<String> {
    let width = ui.available_width();
    let mut selected = None;
    if width >= 720.0 {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            panel(ui, (width - 16.0) / 2.0, colors, |ui| {
                breakdown(ui, report, colors)
            });
            panel(ui, (width - 16.0) / 2.0, colors, |ui| {
                selected = applications(ui, sessions, colors)
            });
        });
    } else {
        panel(ui, width, colors, |ui| breakdown(ui, report, colors));
        panel(ui, width, colors, |ui| {
            selected = applications(ui, sessions, colors)
        });
    }
    selected
}

fn breakdown(ui: &mut egui::Ui, report: &Report, colors: Colors) {
    ui.set_min_height(230.0);
    ui.label(RichText::new("Activity breakdown").size(16.0).strong());
    ui.label(
        RichText::new("How your recorded focus time was spent")
            .size(12.0)
            .color(colors.muted),
    );
    ui.add_space(12.0);
    let parts = [
        ("Non-distracting", report.non_distracting_ms, BLUE),
        (
            "Distracting",
            report.distracting_ms,
            Color32::from_rgb(230, 129, 108),
        ),
        ("Idle", report.idle_ms, Color32::from_rgb(220, 172, 81)),
        ("Unknown", report.unknown_ms, colors.muted),
    ];
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(126.0, 140.0), egui::Sense::hover());
        let center = rect.center();
        ui.painter()
            .circle_stroke(center, 49.0, egui::Stroke::new(13.0, colors.border));
        let mut angle = -std::f32::consts::FRAC_PI_2;
        for (_, ms, color) in parts {
            if ms == 0 || report.focus_ms == 0 {
                continue;
            }
            let sweep = std::f32::consts::TAU * ms as f32 / report.focus_ms as f32;
            let steps = (sweep * 30.0).ceil().max(2.0) as usize;
            let points = (0..=steps)
                .map(|step| {
                    center + egui::Vec2::angled(angle + sweep * step as f32 / steps as f32) * 49.0
                })
                .collect();
            ui.painter()
                .add(egui::Shape::line(points, egui::Stroke::new(13.0, color)));
            angle += sweep;
        }
        ui.painter().text(
            center - egui::vec2(0.0, 7.0),
            egui::Align2::CENTER_CENTER,
            duration(report.focus_ms),
            egui::FontId::proportional(16.0),
            colors.text,
        );
        ui.painter().text(
            center + egui::vec2(0.0, 14.0),
            egui::Align2::CENTER_CENTER,
            "recorded",
            egui::FontId::proportional(11.0),
            colors.muted,
        );
        ui.vertical(|ui| {
            for (label, ms, color) in parts {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 4.0, color);
                    ui.label(RichText::new(format!("{label} · {}", duration(ms))).size(12.0));
                });
            }
        });
    });
    ui.add_space(4.0);
    ui.label(RichText::new("Focus ratio excludes idle and unknown time. Current distraction rules apply to this history.").size(11.0).color(colors.muted));
}

fn applications(ui: &mut egui::Ui, sessions: &[Session], colors: Colors) -> Option<String> {
    ui.set_min_height(230.0);
    ui.label(RichText::new("Top applications").size(16.0).strong());
    ui.label(
        RichText::new("Select a bar to filter your analytics")
            .size(12.0)
            .color(colors.muted),
    );
    ui.add_space(12.0);
    let mut totals = BTreeMap::<&str, u64>::new();
    for interval in sessions.iter().flat_map(|s| &s.activities) {
        if let Activity::App { name, .. } = &interval.activity {
            *totals.entry(name).or_default() += interval.duration_ms;
        }
    }
    let mut apps: Vec<_> = totals.into_iter().collect();
    apps.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let max = apps.first().map_or(1, |(_, ms)| *ms).max(1);
    if apps.is_empty() {
        ui.add_space(20.0);
        ui.label("No application activity in this view.");
        ui.label(RichText::new("Application capture is optional. Enable it in Settings to see this breakdown for future sessions.").size(12.0).color(colors.muted));
    }
    let mut selected = None;
    egui::ScrollArea::vertical()
        .id_salt("ranked_applications")
        .max_height(160.0)
        .show(ui, |ui| {
            for (name, ms) in apps {
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 40.0),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        true,
                        format!("Filter by application: {name} · {}", duration(ms)),
                    )
                });
                if response.hovered() || response.has_focus() {
                    ui.painter().rect_filled(rect.expand(2.0), 5, colors.border);
                }
                let text = ui.painter().layout(
                    name.to_owned(),
                    egui::FontId::proportional(12.0),
                    colors.text,
                    (rect.width() - 86.0).max(1.0),
                );
                // Clip long names to the row; the full name is available on hover and to accessibility.
                ui.painter()
                    .with_clip_rect(egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2((rect.width() - 86.0).max(1.0), 18.0),
                    ))
                    .galley(rect.min, text, colors.text);
                ui.painter().text(
                    rect.right_top(),
                    egui::Align2::RIGHT_TOP,
                    duration(ms),
                    egui::FontId::proportional(12.0),
                    colors.muted,
                );
                let track = egui::Rect::from_min_size(
                    rect.min + egui::vec2(0.0, 24.0),
                    egui::vec2(rect.width(), 6.0),
                );
                ui.painter().rect_filled(track, 3, colors.border);
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(
                        track.min,
                        egui::vec2(track.width() * ms as f32 / max as f32, 6.0),
                    ),
                    3,
                    BLUE,
                );
                if response.clicked() {
                    selected = Some(name.to_owned());
                }
                response.on_hover_text(format!(
                    "{name} · {}\nFilter by this application",
                    duration(ms)
                ));
            }
        });
    selected
}
