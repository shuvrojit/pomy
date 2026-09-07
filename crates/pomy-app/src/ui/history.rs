mod charts;

use super::*;
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use pomy_core::{Activity, HistoryQuery, Report, Session};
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
        let colors = charts::Colors::new(ui.visuals().dark_mode);
        colors.apply(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.spacing_mut().interact_size.y = 32.0;
        ui.label(
            egui::RichText::new("PERSONAL / INSIGHTS")
                .size(10.0)
                .color(colors.muted),
        );
        ui.label(egui::RichText::new("Analytics").size(28.0).strong());
        ui.label(egui::RichText::new("See where your time went.").color(colors.muted));
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            for (period, label) in [
                (Period::Day, "Day"),
                (Period::Week, "Week"),
                (Period::Month, "Month"),
            ] {
                ui.selectable_value(&mut self.period, period, label);
            }
            ui.separator();
            if ui.button("Previous").clicked() {
                self.shift(-1);
            }
            if ui.button("Today").clicked() {
                self.date = Local::now().date_naive();
            }
            if ui.button("Next").clicked() {
                self.shift(1);
            }
        });
        let (range_start, range_end) = self.dates();
        let range_label = match self.period {
            Period::Day => self.date.format("%A, %d %B %Y").to_string(),
            Period::Week => format!(
                "{} – {}",
                range_start.format("%d %b %Y"),
                range_end.pred_opt().unwrap().format("%d %b %Y")
            ),
            Period::Month => self.date.format("%B %Y").to_string(),
        };
        ui.label(egui::RichText::new(range_label).size(14.0).strong());
        ui.add_space(4.0);
        let book = &snapshot.state.boards;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("history_board")
                .width(145.0)
                .truncate()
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
                })
                .response
                .widget_info(|| {
                    let mut info =
                        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Board filter");
                    info.current_text_value = Some(
                        self.board
                            .and_then(|id| book.board(id))
                            .map(|b| b.name.clone())
                            .unwrap_or("All boards".into()),
                    );
                    info
                });
            egui::ComboBox::from_id_salt("history_task")
                .width(145.0)
                .truncate()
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
                })
                .response
                .widget_info(|| {
                    let mut info =
                        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Task filter");
                    info.current_text_value = Some(
                        self.task
                            .and_then(|id| book.task(id))
                            .map(|t| t.title.clone())
                            .unwrap_or("All tasks".into()),
                    );
                    info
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
                .width(145.0)
                .truncate()
                .selected_text(self.app.as_deref().unwrap_or("All applications"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app, None, "All applications");
                    for name in apps {
                        ui.selectable_value(&mut self.app, Some(name.clone()), name);
                    }
                })
                .response
                .widget_info(|| {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::WidgetType::ComboBox,
                        true,
                        "Application filter",
                    );
                    info.current_text_value =
                        Some(self.app.clone().unwrap_or("All applications".into()));
                    info
                });
            if (self.board.is_some() || self.task.is_some() || self.app.is_some())
                && ui.button("Clear filters").clicked()
            {
                self.board = None;
                self.task = None;
                self.app = None;
            }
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
        charts::summary(ui, &report, sessions.len(), colors);
        ui.add_space(6.0);
        charts::trend(ui, &sessions, &query, self.period, (start, end), colors);
        ui.add_space(6.0);
        if let Some(app) = charts::activity(ui, &sessions, &report, colors) {
            self.app = Some(app);
            ui.ctx().request_repaint();
        }
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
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
        egui::CollapsingHeader::new("Calendar")
            .id_salt("analytics_calendar")
            .default_open(true)
            .show(ui, |ui| {
                let cell_width = ((ui.available_width() - 24.0) / 7.0).min(76.0);
                let first = self.date.with_day(1).unwrap();
                let count = (first.checked_add_months(chrono::Months::new(1)).unwrap() - first)
                    .num_days() as u32;
                egui::Grid::new("month_calendar")
                    .spacing([4.0, 4.0])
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
                                        [cell_width, 42.0],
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
        egui::CollapsingHeader::new("Task estimates and actual focus")
            .id_salt("analytics_tasks")
            .default_open(true)
            .show(ui, |ui| {
                for task in book.tasks.values().filter(|t| {
                    self.board.is_none_or(|b| b == t.board_id)
                        && self.task.is_none_or(|id| id == t.id)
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
            ui.label("No sessions in this view. Try another date range or clear the filters.");
        }
        for session in &sessions {
            egui::CollapsingHeader::new(format!(
                "{}  ·  {}  ·  {:?}",
                local_date_time(session.started_at_ms),
                duration(session.duration_ms),
                session.outcome
            ))
            .id_salt(session.id)
            .default_open(true)
            .show(ui, |ui| timeline(ui, session, snapshot));
        }
        egui::CollapsingHeader::new("Break sessions").id_salt("analytics_breaks").default_open(true).show(ui, |ui| {
            ui.small("All breaks in this date range. Breaks have no board, task, or application assignment.");
            for session in snapshot.history.iter().filter(|s| {
                s.mode != Mode::Focus
                    && s.started_at_ms >= query.start_ms
                    && s.started_at_ms < query.end_ms
            }) {
                ui.label(format!(
                    "{}  ·  {}  ·  {}",
                    local_date_time(session.started_at_ms),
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
fn local_date_time(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%a %d %b · %H:%M").to_string())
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
