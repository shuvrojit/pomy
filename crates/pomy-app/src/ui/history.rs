use super::*;
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use pomy_core::{Activity, HistoryQuery, Report, Session};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period {
    Day,
    Week,
    Month,
}

pub(super) struct HistoryView {
    date: NaiveDate,
    period: Period,
    board: Option<Uuid>,
    task: Option<Uuid>,
    app: Option<String>,
}

impl Default for HistoryView {
    fn default() -> Self {
        Self {
            date: Local::now().date_naive(),
            period: Period::Day,
            board: None,
            task: None,
            app: None,
        }
    }
}

impl HistoryView {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        ui.heading("See where your time went.");
        ui.horizontal_wrapped(|ui| {
            for (period, label) in [
                (Period::Day, "Day"),
                (Period::Week, "Week"),
                (Period::Month, "Month"),
            ] {
                ui.selectable_value(&mut self.period, period, label);
            }
            if ui.button("Previous").clicked() {
                self.shift(-1);
            }
            if ui.button("Today").clicked() {
                self.date = Local::now().date_naive();
            }
            if ui.button("Next").clicked() {
                self.shift(1);
            }
            ui.strong(self.date.format("%d %B %Y").to_string());
        });
        let book = &snapshot.state.boards;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("history_board")
                .selected_text(
                    self.board
                        .and_then(|id| book.board(id))
                        .map(|b| b.name.as_str())
                        .unwrap_or("All boards"),
                )
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_value(&mut self.board, None, "All boards")
                        .changed()
                    {
                        self.task = None;
                    }
                    for board in &book.boards {
                        if ui
                            .selectable_value(&mut self.board, Some(board.id), &board.name)
                            .changed()
                        {
                            self.task = None;
                        }
                    }
                });
            egui::ComboBox::from_id_salt("history_task")
                .selected_text(
                    self.task
                        .and_then(|id| book.task(id))
                        .map(|t| t.title.as_str())
                        .unwrap_or("All tasks"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.task, None, "All tasks");
                    for task in book
                        .tasks
                        .values()
                        .filter(|t| self.board.is_none_or(|id| id == t.board_id))
                    {
                        ui.selectable_value(&mut self.task, Some(task.id), &task.title);
                    }
                });
            let apps: std::collections::BTreeSet<_> = snapshot
                .history
                .iter()
                .flat_map(|s| &s.activities)
                .filter_map(|a| {
                    if let Activity::App { name, .. } = &a.activity {
                        Some(name)
                    } else {
                        None
                    }
                })
                .collect();
            egui::ComboBox::from_id_salt("history_app")
                .selected_text(self.app.as_deref().unwrap_or("All applications"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app, None, "All applications");
                    for name in apps {
                        ui.selectable_value(&mut self.app, Some(name.clone()), name);
                    }
                });
        });
        let (start, end) = self.dates();
        let query = HistoryQuery {
            start_ms: midnight(start),
            end_ms: midnight(end),
            board_id: self.board,
            task_id: self.task,
            app: self.app.clone(),
        };
        let sessions = query.select(&snapshot.history);
        let report =
            Report::from_sessions(&sessions, &snapshot.state.preferences.distraction_rules);
        ui.add_space(12.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Focus time: {}", duration(report.focus_ms)));
                ui.label(format!("Focus ratio: {}", percent(report.focus_percent())));
                ui.label(format!("Coverage: {}", percent(report.coverage_percent())));
            });
            ui.label(format!("Idle: {}   ·   Unknown: {}   ·   Distracting: {}", duration(report.idle_ms), duration(report.unknown_ms), duration(report.distracting_ms)));
            ui.small("Focus ratio = non-distracting / classifiable active time. Idle and unknown time are separate. Current rules are applied to recorded history.");
        });
        ui.horizontal(|ui| {
            if ui.button("Export this view as CSV").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV", &["csv"])
                    .set_file_name("pomy-history.csv")
                    .save_file()
            {
                commands.push(Command::ExportCsv {
                    path,
                    query: query.clone(),
                });
            }
            ui.small("Dates use this computer's local time zone.");
        });
        ui.collapsing("Calendar", |ui| {
            let first = self.date.with_day(1).unwrap();
            let count = (first.checked_add_months(chrono::Months::new(1)).unwrap() - first)
                .num_days() as u32;
            egui::Grid::new("month_calendar")
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    for name in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
                        ui.strong(name);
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
                            if ui
                                .add_sized(
                                    [64.0, 42.0],
                                    egui::Button::new(format!(
                                        "{}\n{}",
                                        day.day(),
                                        duration(total)
                                    ))
                                    .selected(day == self.date),
                                )
                                .clicked()
                            {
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
        let mut apps = BTreeMap::<String, u64>::new();
        for activity in sessions.iter().flat_map(|s| &s.activities) {
            if let Activity::App { name, .. } = &activity.activity {
                *apps.entry(name.clone()).or_default() += activity.duration_ms;
            }
        }
        if !apps.is_empty() {
            ui.add_space(12.0);
            ui.strong("Applications");
            let max = *apps.values().max().unwrap();
            let bars = apps
                .iter()
                .enumerate()
                .map(|(i, (name, ms))| {
                    egui_plot::Bar::new(i as f64, *ms as f64 / 60_000.0)
                        .name(name)
                        .fill(ACCENT)
                })
                .collect();
            egui_plot::Plot::new("app_chart")
                .height(160.0)
                .allow_drag(false)
                .allow_zoom(false)
                .allow_scroll(false)
                .show(ui, |plot| {
                    plot.bar_chart(egui_plot::BarChart::new("Minutes by application", bars));
                });
            for (name, ms) in apps {
                ui.horizontal(|ui| {
                    ui.label(&name);
                    ui.add(
                        egui::ProgressBar::new(ms as f32 / max as f32)
                            .desired_width(180.0)
                            .text(duration(ms)),
                    );
                });
            }
        }
        ui.collapsing("Task estimates and actual focus", |ui| {
            for task in book.tasks.values().filter(|t| {
                self.board.is_none_or(|b| b == t.board_id) && self.task.is_none_or(|id| id == t.id)
            }) {
                let actual: u64 = sessions.iter().map(|s| s.time_for_task(task.id)).sum();
                ui.label(format!(
                    "{}  ·  {} in this view / {} min estimated",
                    task.title,
                    duration(actual),
                    task.estimate_minutes
                ));
            }
        });
        ui.add_space(12.0);
        ui.strong("Session timeline");
        if sessions.is_empty() {
            ui.label("No recorded focus in this view. Start a session to build your history.");
        }
        for session in &sessions {
            egui::CollapsingHeader::new(format!(
                "{}  ·  {}  ·  {:?}",
                local_time(session.started_at_ms),
                duration(session.duration_ms),
                session.outcome
            ))
            .id_salt(session.id)
            .show(ui, |ui| timeline(ui, session, snapshot));
        }
        ui.collapsing("Break sessions", |ui| {
            for session in snapshot.history.iter().filter(|s| {
                s.mode != Mode::Focus
                    && s.started_at_ms >= query.start_ms
                    && s.started_at_ms < query.end_ms
            }) {
                ui.label(format!(
                    "{}  ·  {}  ·  {}",
                    local_time(session.started_at_ms),
                    mode_name(session.mode),
                    duration(session.duration_ms)
                ));
            }
        });
    }
    fn dates(&self) -> (NaiveDate, NaiveDate) {
        match self.period {
            Period::Day => (self.date, self.date.succ_opt().unwrap()),
            Period::Week => {
                let start = self.date
                    - chrono::Duration::days(self.date.weekday().num_days_from_monday() as i64);
                (start, start + chrono::Duration::days(7))
            }
            Period::Month => {
                let start = self.date.with_day(1).unwrap();
                (
                    start,
                    start.checked_add_months(chrono::Months::new(1)).unwrap(),
                )
            }
        }
    }
    fn shift(&mut self, direction: i64) {
        self.date = match self.period {
            Period::Day => self.date + chrono::Duration::days(direction),
            Period::Week => self.date + chrono::Duration::days(7 * direction),
            Period::Month => if direction > 0 {
                self.date.checked_add_months(chrono::Months::new(1))
            } else {
                self.date.checked_sub_months(chrono::Months::new(1))
            }
            .unwrap_or(self.date),
        };
    }
}

fn timeline(ui: &mut egui::Ui, session: &Session, snapshot: &Snapshot) {
    for interval in &session.activities {
        let label = match &interval.activity {
            Activity::App { name, title } => format!(
                "{name}{}",
                title
                    .as_ref()
                    .map(|t| format!(" · {t}"))
                    .unwrap_or_default()
            ),
            Activity::Idle => "Idle".into(),
            Activity::Unknown(reason) => format!("Unknown · {reason}"),
        };
        let task = interval
            .target
            .as_ref()
            .and_then(|t| t.task_id)
            .and_then(|id| snapshot.state.boards.task(id))
            .map(|t| t.title.as_str())
            .unwrap_or("Unassigned");
        ui.label(format!(
            "{}   {}   {}   ·   {}",
            local_time(interval.started_at_ms),
            duration(interval.duration_ms),
            label,
            task
        ));
    }
}
pub(super) fn duration(ms: u64) -> String {
    if ms < 60_000 {
        format!("{} s", ms / 1_000)
    } else if ms < 3_600_000 {
        format!("{} min", ms / 60_000)
    } else {
        format!("{} h {} min", ms / 3_600_000, ms / 60_000 % 60)
    }
}
fn percent(value: Option<f64>) -> String {
    value
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "—".into())
}
fn local_time(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "Unknown time".into())
}
fn midnight(date: NaiveDate) -> i64 {
    // Some zones skip midnight at a DST transition. Use the first valid local
    // instant on that date; selecting a day still excludes the adjacent day.
    (0..=24)
        .find_map(|hour| {
            Local
                .from_local_datetime(
                    &(date.and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::hours(hour)),
                )
                .earliest()
        })
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}
