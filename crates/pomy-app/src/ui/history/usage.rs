use super::{HistoryView, charts, local_time};
use crate::{Command, Snapshot};
use eframe::egui::{self, RichText};
use pomy_core::{Activity, HistoryQuery, UsageInterval};
use std::collections::BTreeMap;

impl HistoryView {
    pub(super) fn usage(
        &self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        query: &HistoryQuery,
        colors: charts::Colors,
        commands: &mut Vec<Command>,
    ) {
        let mut selected = query.select_usage(&snapshot.usage);
        if let Some(current) = &snapshot.current_usage {
            selected.extend(query.select_usage(std::slice::from_ref(current)));
        }
        let apps: Vec<_> = selected
            .iter()
            .filter(|interval| matches!(interval.activity, Activity::App { .. }))
            .collect();
        let total: u64 = apps.iter().map(|interval| interval.duration_ms).sum();
        let assigned: u64 = apps
            .iter()
            .filter(|interval| {
                interval
                    .target
                    .as_ref()
                    .is_some_and(|target| target.task_id.is_some())
            })
            .map(|interval| interval.duration_ms)
            .sum();
        let unassigned = total.saturating_sub(assigned);
        let mut by_app = BTreeMap::<String, u64>::new();
        for interval in &apps {
            if let Activity::App { name, .. } = &interval.activity {
                *by_app.entry(name.clone()).or_default() += interval.duration_ms;
            }
        }
        let width = ui.available_width();
        charts::panel(ui, width, colors, |ui| {
            ui.label(RichText::new("Application usage").size(16.0).strong());
            ui.label(
                RichText::new("Foreground applications recorded while Pomy is running, including time outside focus sessions.")
                    .size(12.0)
                    .color(colors.muted),
            );
            if ui.button("Export application usage CSV").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("pomy-application-usage.csv")
                    .save_file()
            {
                commands.push(Command::ExportUsageCsv {
                    path,
                    query: query.clone(),
                });
            }
            ui.add_space(8.0);
            if apps.is_empty() {
                ui.label("No application usage recorded for this view.");
                ui.label(
                    RichText::new(if snapshot.state.preferences.capture_activity {
                        "No application observations in this range. Try another date or check desktop capabilities in Settings."
                    } else {
                        "Enable application usage recording in Settings to collect future activity."
                    })
                    .size(12.0)
                    .color(colors.muted),
                );
                return;
            }

            ui.horizontal_wrapped(|ui| {
                metric(ui, "Recorded application usage", total, colors);
                metric(ui, "Attached to tasks", assigned, colors);
                metric(ui, "Unassigned", unassigned, colors);
            });
            ui.add_space(8.0);
            let bars = by_app
                .iter()
                .enumerate()
                .map(|(index, (name, ms))| {
                    egui_plot::Bar::new(index as f64, *ms as f64 / 60_000.0)
                        .name(format!("{name} · {}", usage_duration(*ms)))
                        .width(0.68)
                        .fill(charts::BLUE)
                })
                .collect();
            let count = by_app.len();
            egui_plot::Plot::new("application_usage_chart")
                .height(145.0)
                .allow_drag(false)
                .allow_zoom(false)
                .allow_scroll(false)
                .allow_boxed_zoom(false)
                .allow_double_click_reset(false)
                .show_background(false)
                .show_grid([false, true])
                .grid_color(colors.border)
                .include_x(-0.7)
                .include_x(count as f64 - 0.3)
                .include_y(0.0)
                .x_axis_formatter(|mark, _| {
                    if mark.value < 0.0 || mark.value.fract().abs() > f64::EPSILON {
                        return String::new();
                    }
                    by_app
                        .keys()
                        .nth(mark.value as usize)
                        .cloned()
                        .unwrap_or_default()
                })
                .y_axis_formatter(|mark, _| {
                    if mark.value <= 0.0 {
                        "0".into()
                    } else {
                        usage_duration((mark.value * 60_000.0) as u64)
                    }
                })
                .show(ui, |plot| {
                    plot.bar_chart(
                        egui_plot::BarChart::new("Application usage", bars)
                            .element_formatter(Box::new(|bar, _| bar.name.clone())),
                    )
                });
            let latest = apps
                .iter()
                .max_by_key(|interval| interval.started_at_ms)
                .unwrap();
            latest_details(ui, latest, snapshot, colors);
        });
    }
}

fn metric(ui: &mut egui::Ui, title: &str, ms: u64, colors: charts::Colors) {
    ui.vertical(|ui| {
        ui.label(RichText::new(title).size(11.0).color(colors.muted));
        let value = usage_duration(ms);
        ui.label(RichText::new(&value).size(20.0).strong())
            .widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Label,
                    true,
                    format!("{title}: {value}"),
                )
            });
    });
}

fn latest_details(
    ui: &mut egui::Ui,
    interval: &UsageInterval,
    snapshot: &Snapshot,
    colors: charts::Colors,
) {
    let (name, title) = match &interval.activity {
        Activity::App { name, title } => (name.as_str(), title.as_deref()),
        Activity::Idle => ("Idle", None),
        Activity::Unknown(reason) => (reason.as_str(), None),
    };
    let task = interval
        .target
        .as_ref()
        .and_then(|target| target.task_id)
        .and_then(|id| snapshot.state.boards.task(id))
        .map(|task| task.title.as_str())
        .unwrap_or("Unassigned");
    ui.separator();
    ui.label(RichText::new("Latest usage").strong());
    ui.label(format!(
        "{} · {} · {}",
        local_time(interval.started_at_ms),
        name,
        usage_duration(interval.duration_ms)
    ));
    if let Some(title) = title {
        ui.label(RichText::new(title).size(12.0).color(colors.muted));
    }
    ui.label(format!("Task: {task}"));
}

fn usage_duration(ms: u64) -> String {
    if ms < 60_000 {
        format!("{} s", ms / 1_000)
    } else if ms < 3_600_000 {
        let minutes = ms / 60_000;
        let seconds = ms / 1_000 % 60;
        if seconds == 0 {
            format!("{minutes} min")
        } else {
            format!("{minutes} min {seconds} s")
        }
    } else {
        let hours = ms / 3_600_000;
        let minutes = ms / 60_000 % 60;
        format!("{hours} h {minutes} min")
    }
}
