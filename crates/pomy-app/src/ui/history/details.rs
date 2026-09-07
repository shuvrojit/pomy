use super::{HistoryView, Period, charts, duration, local_date_time, midnight, timeline};
use crate::Snapshot;
use chrono::Datelike;
use eframe::egui::{self, RichText};
use pomy_core::{HistoryQuery, Mode, Session, SessionOutcome};

fn section(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    colors: charts::Colors,
    add: impl FnOnce(&mut egui::Ui),
) {
    charts::panel(ui, width, colors, |ui| {
        egui::CollapsingHeader::new(RichText::new(title).size(16.0).strong())
            .id_salt(("analytics_details", title))
            .default_open(true)
            .show(ui, |ui| {
                ui.add_space(6.0);
                add(ui);
            });
    });
}

impl HistoryView {
    pub(super) fn details(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        query: &HistoryQuery,
        sessions: &[Session],
        colors: charts::Colors,
    ) {
        let width = ui.available_width();
        ui.spacing_mut().item_spacing.y = 12.0;
        if width >= 900.0 {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let width = (width - 16.0) / 2.0;
                self.calendar(ui, width, snapshot, query, colors);
                self.tasks(ui, width, snapshot, sessions, colors);
            });
        } else {
            self.calendar(ui, width, snapshot, query, colors);
            self.tasks(ui, width, snapshot, sessions, colors);
        }
        section(ui, width, "Session timeline", colors, |ui| {
            if sessions.is_empty() {
                ui.weak("No sessions in this view. Try another date range or clear the filters.");
            }
            for session in sessions {
                let outcome = match session.outcome {
                    SessionOutcome::Completed => "Completed",
                    SessionOutcome::InProgress => "In progress",
                    SessionOutcome::Partial => "Partial session",
                };
                egui::CollapsingHeader::new(format!(
                    "{}  ·  {}  ·  {outcome}",
                    local_date_time(session.started_at_ms),
                    duration(session.duration_ms),
                ))
                .id_salt(("analytics_session", session.id))
                .default_open(true)
                .show(ui, |ui| timeline(ui, session, snapshot));
            }
        });
        section(ui, width, "Break sessions", colors, |ui| {
            ui.weak(
                "All breaks in this date range, regardless of board, task, or application filters.",
            );
            let mut breaks = snapshot
                .history
                .iter()
                .filter(|s| {
                    s.mode != Mode::Focus
                        && s.started_at_ms >= query.start_ms
                        && s.started_at_ms < query.end_ms
                })
                .peekable();
            if breaks.peek().is_none() {
                ui.label("No breaks in this date range.");
            }
            for session in breaks {
                let mode = if session.mode == Mode::ShortBreak {
                    "Short break"
                } else {
                    "Long break"
                };
                ui.label(format!(
                    "{}  ·  {mode}  ·  {}",
                    local_date_time(session.started_at_ms),
                    duration(session.duration_ms),
                ));
            }
        });
    }

    fn calendar(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        snapshot: &Snapshot,
        query: &HistoryQuery,
        colors: charts::Colors,
    ) {
        section(ui, width, "Calendar", colors, |ui| {
            ui.strong(self.date.format("%B %Y").to_string());
            ui.weak("Select a day to see its focus activity.");
            let cell_width = ((ui.available_width() - 24.0) / 7.0).max(1.0);
            let first = self.date.with_day(1).unwrap();
            let count = (first.checked_add_months(chrono::Months::new(1)).unwrap() - first)
                .num_days() as u32;
            ui.spacing_mut().button_padding = egui::vec2(4.0, 6.0);
            egui::Grid::new("month_calendar")
                .spacing([4.0, 4.0])
                .show(ui, |ui| {
                    for name in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
                        ui.add_sized(
                            [cell_width, 22.0],
                            egui::Label::new(RichText::new(name).small().color(colors.muted)),
                        );
                    }
                    ui.end_row();
                    let offset = first.weekday().num_days_from_monday();
                    for index in 0..(offset + count).div_ceil(7) * 7 {
                        if index < offset || index >= offset + count {
                            ui.label("");
                        } else {
                            let day = first.with_day(index - offset + 1).unwrap();
                            let day_query = HistoryQuery {
                                start_ms: midnight(day),
                                end_ms: midnight(day.succ_opt().unwrap()),
                                ..query.clone()
                            };
                            let total: u64 = day_query
                                .select(&snapshot.history)
                                .iter()
                                .map(|s| s.duration_ms)
                                .sum();
                            let response = ui.add_sized(
                                [cell_width, 44.0],
                                egui::Button::new(
                                    RichText::new(format!("{}\n{}", day.day(), duration(total)))
                                        .size(11.0),
                                )
                                .selected(day == self.date),
                            );
                            response.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::Button,
                                    true,
                                    day == self.date,
                                    format!(
                                        "{} · {} focused",
                                        day.format("%A, %d %B %Y"),
                                        duration(total)
                                    ),
                                )
                            });
                            if response.clicked() {
                                self.date = day;
                                self.period = Period::Day;
                            }
                        }
                        if index % 7 == 6 {
                            ui.end_row();
                        }
                    }
                });
        });
    }

    fn tasks(
        &self,
        ui: &mut egui::Ui,
        width: f32,
        snapshot: &Snapshot,
        sessions: &[Session],
        colors: charts::Colors,
    ) {
        section(ui, width, "Task estimates and actual focus", colors, |ui| {
            ui.weak("Focus in this view compared with each task's total estimate.");
            let mut tasks: Vec<_> = snapshot
                .state
                .boards
                .tasks
                .values()
                .filter(|t| {
                    self.board.is_none_or(|b| b == t.board_id)
                        && self.task.is_none_or(|id| id == t.id)
                })
                .collect();
            tasks.sort_by(|a, b| a.title.cmp(&b.title).then(a.id.cmp(&b.id)));
            if tasks.is_empty() {
                ui.label("No tasks match this view.");
            }
            for (index, task) in tasks.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                let actual: u64 = sessions.iter().map(|s| s.time_for_task(task.id)).sum();
                ui.strong(&task.title);
                let estimate = if task.estimate_minutes == 0 {
                    "No estimate".into()
                } else {
                    format!("{} min estimated", task.estimate_minutes)
                };
                ui.label(format!("{} focused · {estimate}", duration(actual)));
                if task.estimate_minutes > 0 {
                    let fraction = actual as f64 / (task.estimate_minutes as f64 * 60_000.0);
                    ui.add(
                        egui::ProgressBar::new(fraction.min(1.0) as f32)
                            .fill(charts::BLUE)
                            .desired_height(6.0),
                    );
                }
            }
        });
    }
}
