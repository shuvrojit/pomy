use super::{charts, local_date_time};
use crate::Snapshot;
use chrono::{Local, TimeZone};
use eframe::egui::{self, RichText};
use pomy_core::{Activity, ActivityInterval, FocusTarget, Session, SessionOutcome};

pub(super) fn session_card(
    ui: &mut egui::Ui,
    session: &Session,
    snapshot: &Snapshot,
    colors: charts::Colors,
) {
    let outcome = match session.outcome {
        SessionOutcome::Completed => "Completed",
        SessionOutcome::InProgress => "In progress",
        SessionOutcome::Partial => "Partial",
        SessionOutcome::Manual => "Manual entry",
    };
    let end = session.ended_at_ms.unwrap_or_else(|| {
        session
            .started_at_ms
            .saturating_add(session.duration_ms.min(i64::MAX as u64) as i64)
    });
    let summary = format!("{} · {outcome}", local_date_time(session.started_at_ms));

    egui::Frame::group(ui.style())
        .fill(colors.surface)
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(10)
        .inner_margin(12)
        .show(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new(summary).strong())
                .id_salt(("analytics_session", session.id))
                .default_open(true)
                .show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "{}–{}",
                                local_clock(session.started_at_ms),
                                local_clock(end)
                            ))
                            .color(colors.muted),
                        );
                        ui.label(
                            RichText::new(format!(
                                "{} {}",
                                precise_duration(session.duration_ms),
                                if session.outcome == SessionOutcome::Manual {
                                    "manually added"
                                } else {
                                    "recorded focus"
                                }
                            ))
                            .strong(),
                        );
                    });
                    let tasks = session_task_context(session, snapshot);
                    if !tasks.is_empty() {
                        ui.add(
                            egui::Label::new(RichText::new(&tasks).size(12.0).color(colors.muted))
                                .truncate(),
                        )
                        .on_hover_text(tasks);
                    }
                    if session.activities.is_empty() {
                        ui.weak(if session.outcome == SessionOutcome::Manual {
                            "Time added to this task manually. No application activity is attached."
                        } else {
                            "No application activity was recorded for this session."
                        });
                        return;
                    }
                    let groups = group_intervals(&session.activities);
                    let raw_id = ui.make_persistent_id(("individual_activity_records", session.id));
                    let mut show_individual = ui
                        .ctx()
                        .data_mut(|d| d.get_persisted::<bool>(raw_id))
                        .unwrap_or(false);
                    if ui
                        .checkbox(&mut show_individual, "Show individual records")
                        .changed()
                    {
                        ui.ctx()
                            .data_mut(|d| d.insert_persisted(raw_id, show_individual));
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} activity {} · {} {}",
                            groups.len(),
                            if groups.len() == 1 { "block" } else { "blocks" },
                            session.activities.len(),
                            if session.activities.len() == 1 {
                                "record"
                            } else {
                                "records"
                            },
                        ))
                        .size(12.0)
                        .color(colors.muted),
                    );
                    ui.add_space(4.0);
                    let varied_tasks = has_varied_task_context(&session.activities);
                    for (index, group) in groups.iter().enumerate() {
                        if index > 0 {
                            ui.separator();
                        }
                        activity_row(ui, group, snapshot, colors, varied_tasks, show_individual);
                    }
                });
        });
}

#[derive(Clone)]
struct ActivityGroup<'a> {
    intervals: Vec<&'a ActivityInterval>,
    duration_ms: u64,
}

fn group_intervals(intervals: &[ActivityInterval]) -> Vec<ActivityGroup<'_>> {
    let mut groups: Vec<ActivityGroup<'_>> = Vec::new();
    for interval in intervals {
        let can_append = groups
            .last()
            .and_then(|g| g.intervals.last())
            .is_some_and(|previous| {
                previous.activity == interval.activity
                    && previous.target == interval.target
                    && previous.offset_ms.checked_add(previous.duration_ms)
                        == Some(interval.offset_ms)
                    && previous
                        .started_at_ms
                        .saturating_add(previous.duration_ms.min(i64::MAX as u64) as i64)
                        .abs_diff(interval.started_at_ms)
                        <= 1
            });
        if can_append {
            let group = groups.last_mut().unwrap();
            group.duration_ms = group.duration_ms.saturating_add(interval.duration_ms);
            group.intervals.push(interval);
        } else {
            groups.push(ActivityGroup {
                intervals: vec![interval],
                duration_ms: interval.duration_ms,
            });
        }
    }
    groups
}

fn activity_row(
    ui: &mut egui::Ui,
    group: &ActivityGroup<'_>,
    snapshot: &Snapshot,
    colors: charts::Colors,
    show_task: bool,
    show_individual: bool,
) {
    let first = group.intervals[0];
    let last = *group.intervals.last().unwrap();
    let (primary, title, state_color) = match &first.activity {
        Activity::App { name, title } => (name.as_str(), title.as_deref(), colors.text),
        Activity::Idle => ("Idle", None, egui::Color32::from_rgb(230, 170, 65)),
        Activity::Unknown(reason) => ("Unknown", Some(reason.as_str()), colors.muted),
    };
    let title_text = title.unwrap_or("");
    let task = task_name(first.target.as_ref(), snapshot);
    let start = first.started_at_ms;
    let end = last
        .started_at_ms
        .saturating_add(last.duration_ms.min(i64::MAX as u64) as i64);
    egui::Frame::new()
        .fill(
            state_color.gamma_multiply(if matches!(first.activity, Activity::App { .. }) {
                0.035
            } else {
                0.11
            }),
        )
        .corner_radius(7)
        .inner_margin(egui::Margin::symmetric(9, 7))
        .show(ui, |ui| {
            let width = ui.available_width();
            let detail_width = 150.0_f32.min(width * 0.42);
            let title_width = (width - detail_width - ui.spacing().item_spacing.x).max(1.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(title_width, 1.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(title_width);
                        ui.label(RichText::new(primary).strong().color(colors.text));
                        if !title_text.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title_text).size(12.0).color(colors.muted),
                                )
                                .truncate(),
                            )
                            .on_hover_text(title_text);
                        }
                        if show_individual && group.intervals.len() > 1 {
                            for record in &group.intervals {
                                ui.small(format!(
                                    "{}–{} · {}",
                                    local_clock(record.started_at_ms),
                                    local_clock(record.started_at_ms.saturating_add(
                                        record.duration_ms.min(i64::MAX as u64) as i64
                                    )),
                                    precise_duration(record.duration_ms),
                                ));
                            }
                        }
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(detail_width, 1.0),
                    egui::Layout::top_down(egui::Align::Max),
                    |ui| {
                        ui.set_width(detail_width);
                        ui.label(
                            RichText::new(format!("{}–{}", local_clock(start), local_clock(end)))
                                .size(12.0)
                                .color(colors.muted),
                        );
                        ui.label(RichText::new(precise_duration(group.duration_ms)).strong());
                    },
                );
            });
            if show_task {
                ui.add_space(3.0);
                ui.label(RichText::new(task).size(11.0).color(colors.muted));
            }
        });
}

fn task_name(target: Option<&FocusTarget>, snapshot: &Snapshot) -> String {
    target
        .and_then(|target| target.task_id)
        .and_then(|id| snapshot.state.boards.task(id))
        .map(|task| task.title.clone())
        .unwrap_or_else(|| "Unassigned".into())
}

fn session_task_context(session: &Session, snapshot: &Snapshot) -> String {
    let mut tasks = Vec::<String>::new();
    for allocation in &session.allocations {
        let task = task_name(allocation.target.as_ref(), snapshot);
        if !tasks.contains(&task) {
            tasks.push(task);
        }
    }
    tasks.join(" · ")
}

fn has_varied_task_context(intervals: &[ActivityInterval]) -> bool {
    intervals.first().is_some_and(|first| {
        intervals
            .iter()
            .skip(1)
            .any(|interval| interval.target != first.target)
    })
}

fn local_clock(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|value| value.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "Unknown time".into())
}

fn precise_duration(ms: u64) -> String {
    if ms < 60_000 {
        if ms.is_multiple_of(1_000) {
            format!("{} s", ms / 1_000)
        } else {
            format!("{:.1} s", ms as f64 / 1_000.0)
        }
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
        if minutes == 0 {
            format!("{hours} h")
        } else {
            format!("{hours} h {minutes} min")
        }
    }
}
