use super::boards::{BLUE, BoardColors};
use crate::{Command, Snapshot};
use chrono::{DateTime, Duration, Local, LocalResult, NaiveDate, NaiveTime, TimeZone, Timelike};
use eframe::egui::{self, Color32, RichText};
use pomy_core::Task;
use uuid::Uuid;

pub(super) struct ManualTimeEditor {
    task_id: Uuid,
    task_title: String,
    session_id: Uuid,
    date: String,
    time: String,
    duration: String,
    focus_date: bool,
    submitted: bool,
    notice_before_submit: Option<String>,
    rejection_notice: Option<String>,
}

impl ManualTimeEditor {
    pub(super) fn new(task: &Task) -> Self {
        let now = Local::now()
            .with_second(0)
            .unwrap()
            .with_nanosecond(0)
            .unwrap();
        let start = now - Duration::minutes(25);
        Self {
            task_id: task.id,
            task_title: task.title.clone(),
            session_id: Uuid::new_v4(),
            date: start.format("%Y-%m-%d").to_string(),
            time: start.format("%H:%M").to_string(),
            duration: "25".into(),
            focus_date: true,
            submitted: false,
            notice_before_submit: None,
            rejection_notice: None,
        }
    }

    /// Returns true when the editor can be dismissed.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) -> bool {
        let saved = snapshot
            .history
            .iter()
            .any(|session| session.id == self.session_id);
        if self.submitted && snapshot.error.is_none() && saved {
            return true;
        }
        let task_available = self.task_is_available(snapshot);
        if self.submitted && snapshot.error.is_none() && !saved && !task_available {
            // The command may have been rejected against newer board state while
            // this editor still held an older snapshot. The current snapshot is
            // enough to make the correction actionable, even if its notice repeats.
            self.submitted = false;
            self.rejection_notice =
                Some("Restore this task and its board before adding time".to_owned());
        }
        if task_available
            && self.rejection_notice.as_deref()
                == Some("Restore this task and its board before adding time")
        {
            self.rejection_notice = None;
        }
        if self.submitted
            && snapshot.error.is_none()
            && !saved
            && task_available
            && snapshot.notice != self.notice_before_submit
        {
            self.rejection_notice = snapshot.notice.clone();
            self.submitted = false;
        }
        let failed = snapshot.error.is_some();
        let waiting = self.submitted && !failed;
        let editable = !waiting && snapshot.error.is_none();
        let colors = BoardColors::new(ctx.global_style().visuals.dark_mode);
        let mut cancel = false;
        let mut save = false;
        let keyboard_save =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let modal = egui::Modal::new(egui::Id::new(("manual_time", self.session_id)))
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(16)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                colors.apply(ui);
                ui.set_width(500.0_f32.min(ctx.content_rect().width() - 64.0).max(250.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Add time to task").size(24.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        cancel = ui
                            .add_enabled(
                                !waiting,
                                egui::Button::new("×").min_size([32.0, 32.0].into()),
                            )
                            .on_hover_text(if failed {
                                "Close; keep this entry available to retry"
                            } else {
                                "Discard this entry"
                            })
                            .clicked();
                    });
                });
                egui::ScrollArea::vertical()
                    .id_salt("manual_time_body")
                    .max_height((ctx.content_rect().height() - 220.0).clamp(120.0, 420.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new(&self.task_title).color(colors.muted));
                        ui.label(
                            RichText::new(
                                "Adds to this task’s focus time without starting the timer.",
                            )
                            .size(12.0)
                            .color(colors.muted),
                        );
                        ui.add_space(12.0);

                        if let Some(error) = &snapshot.error {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                RichText::new(if self.submitted {
                                    "Time not saved"
                                } else {
                                    "Storage unavailable"
                                })
                                .strong(),
                            )
                            .on_hover_text(error);
                            ui.label("Pomy couldn't write to storage. Retry to save this entry.");
                            ui.add_space(8.0);
                        }
                        if let Some(notice) = &self.rejection_notice {
                            ui.colored_label(ui.visuals().error_fg_color, notice);
                        }
                        if !task_available && self.rejection_notice.is_none() {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                "Restore this task and its board before adding time",
                            );
                        }

                        ui.add_enabled_ui(editable, |ui| {
                            let date_label = ui.label(RichText::new("Date (YYYY-MM-DD)").strong());
                            let date_field = ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.date)
                                        .desired_width(f32::INFINITY)
                                        .margin(egui::vec2(12.0, 9.0)),
                                )
                                .labelled_by(date_label.id);
                            if std::mem::take(&mut self.focus_date) {
                                date_field.request_focus();
                            }
                            ui.horizontal(|ui| {
                                if ui.small_button("Today").clicked() {
                                    self.date = Local::now().format("%Y-%m-%d").to_string();
                                }
                                if ui.small_button("Yesterday").clicked() {
                                    self.date = (Local::now() - Duration::days(1))
                                        .format("%Y-%m-%d")
                                        .to_string();
                                }
                            });
                            let time_label = ui.label(RichText::new("Start time (HH:MM)").strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.time)
                                    .desired_width(f32::INFINITY)
                                    .margin(egui::vec2(12.0, 9.0)),
                            )
                            .labelled_by(time_label.id);
                            let duration_label =
                                ui.label(RichText::new("Duration (minutes)").strong());
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.duration)
                                        .desired_width(110.0)
                                        .margin(egui::vec2(12.0, 9.0)),
                                )
                                .labelled_by(duration_label.id);
                                for minutes in [15, 25, 30, 60] {
                                    if ui.small_button(minutes.to_string()).clicked() {
                                        self.duration = minutes.to_string();
                                    }
                                }
                            });
                        });

                        if let Some((start, minutes)) = self.valid_entry()
                            && let Some(end) =
                                start.checked_add_signed(Duration::minutes(minutes as i64))
                        {
                            let local_end = end.with_timezone(&Local);
                            ui.label(
                                RichText::new(format!(
                                    "Ends {} at {}",
                                    local_end.format("%b %-d"),
                                    local_end.format("%H:%M")
                                ))
                                .color(colors.muted),
                            );
                            if end > Local::now() {
                                ui.colored_label(
                                    ui.visuals().error_fg_color,
                                    "The end time must be in the past.",
                                );
                            }
                        } else if let Some(message) = self.validation_error() {
                            ui.colored_label(ui.visuals().error_fg_color, message);
                        }
                    });

                ui.add_space(12.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let shortcut = if cfg!(target_os = "macos") {
                        "⌘ Enter to add"
                    } else {
                        "Ctrl + Enter to add"
                    };
                    ui.label(
                        RichText::new(if waiting { "Saving…" } else { shortcut })
                            .size(11.0)
                            .color(colors.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if failed {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Retry save").color(Color32::WHITE),
                                    )
                                    .fill(BLUE)
                                    .min_size([110.0, 38.0].into()),
                                )
                                .clicked()
                            {
                                commands.push(Command::RetrySave);
                            }
                        } else {
                            save = ui
                                .add_enabled(
                                    !waiting
                                        && !failed
                                        && task_available
                                        && self.entry_is_in_past(),
                                    egui::Button::new(
                                        RichText::new("Save time").color(Color32::WHITE),
                                    )
                                    .fill(BLUE)
                                    .min_size([110.0, 38.0].into()),
                                )
                                .clicked();
                        }
                        cancel |= ui
                            .add_enabled(
                                !waiting,
                                egui::Button::new(if failed { "Close" } else { "Cancel" })
                                    .min_size([80.0, 38.0].into()),
                            )
                            .clicked();
                    });
                });
            });
        cancel |= !waiting
            && modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if keyboard_save && !waiting && !failed && task_available && self.entry_is_in_past() {
            save = true;
        }
        if save && let Some((start, minutes)) = self.valid_entry() {
            commands.push(Command::AddManualTime {
                id: self.session_id,
                task_id: self.task_id,
                started_at_ms: start.timestamp_millis(),
                duration_minutes: minutes,
            });
            self.notice_before_submit = snapshot.notice.clone();
            self.rejection_notice = None;
            self.submitted = true;
        }
        cancel
    }

    fn valid_entry(&self) -> Option<(DateTime<Local>, u32)> {
        let date = NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").ok()?;
        let time = NaiveTime::parse_from_str(&self.time, "%H:%M").ok()?;
        let minutes = self.duration.parse::<u32>().ok()?;
        if !(1..=1440).contains(&minutes) {
            return None;
        }
        match Local.from_local_datetime(&date.and_time(time)) {
            LocalResult::Single(start) => Some((start, minutes)),
            LocalResult::Ambiguous(_, _) | LocalResult::None => None,
        }
    }

    fn entry_is_in_past(&self) -> bool {
        self.valid_entry().is_some_and(|(start, minutes)| {
            start
                .checked_add_signed(Duration::minutes(minutes as i64))
                .is_some_and(|end| end <= Local::now())
        })
    }

    fn task_is_available(&self, snapshot: &Snapshot) -> bool {
        snapshot
            .state
            .boards
            .task(self.task_id)
            .is_some_and(|task| {
                !task.archived
                    && snapshot
                        .state
                        .boards
                        .board(task.board_id)
                        .is_some_and(|board| !board.archived)
            })
    }

    fn validation_error(&self) -> Option<&'static str> {
        let date = NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").ok();
        let time = NaiveTime::parse_from_str(&self.time, "%H:%M").ok();
        if date.is_none() {
            return Some("Enter a valid date in YYYY-MM-DD format.");
        }
        if time.is_none() {
            return Some("Enter a valid start time in HH:MM format.");
        }
        match Local.from_local_datetime(&date.unwrap().and_time(time.unwrap())) {
            LocalResult::Ambiguous(_, _) => {
                return Some("This local time occurs twice. Choose another start time.");
            }
            LocalResult::None => {
                return Some(
                    "This local time does not exist because the clock changes. Choose another time.",
                );
            }
            LocalResult::Single(_) => {}
        }
        match self.duration.parse::<u32>() {
            Ok(1..=1440) => self
                .valid_entry()
                .and_then(|(start, minutes)| {
                    start.checked_add_signed(Duration::minutes(minutes as i64))
                })
                .map_or(
                    Some("This date and duration are outside the supported range."),
                    |end| {
                        if end > Local::now() {
                            Some("The end time must be in the past.")
                        } else {
                            None
                        }
                    },
                ),
            Ok(_) => Some("Duration must be between 1 and 1440 minutes."),
            Err(_) => Some("Enter a duration between 1 and 1440 minutes."),
        }
    }
}
