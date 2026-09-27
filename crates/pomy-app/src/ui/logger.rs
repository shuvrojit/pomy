use super::boards::{BLUE, BoardColors};
use super::copy_button;
use crate::{Command, Snapshot};
use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::{self, RichText};
use std::collections::BTreeMap;
mod calendar;
mod mentions;
mod preview;
use mentions::MentionPicker;

struct Draft {
    text: String,
}

struct PendingSave {
    id: uuid::Uuid,
    date: String,
    text: String,
}

pub(super) struct LogView {
    date: NaiveDate,
    date_input: String,
    invalid_date: bool,
    drafts: BTreeMap<String, Draft>,
    in_flight: Option<PendingSave>,
    preview: bool,
    mention: Option<MentionPicker>,
    cursor: Option<egui::text::CCursorRange>,
    focus_editor: bool,
    calendar_month: Option<NaiveDate>,
    dismissed_mention: Option<usize>,
}

impl Default for LogView {
    fn default() -> Self {
        let date = Local::now().date_naive();
        Self {
            date,
            date_input: date.to_string(),
            invalid_date: false,
            drafts: BTreeMap::new(),
            in_flight: None,
            preview: false,
            mention: None,
            cursor: None,
            focus_editor: false,
            calendar_month: None,
            dismissed_mention: None,
        }
    }
}

impl LogView {
    fn select(&mut self, date: NaiveDate) {
        self.date = date;
        self.date_input = date.to_string();
        self.invalid_date = false;
        self.calendar_month = None;
        self.dismissed_mention = None;
        self.cursor = None;
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot) -> Option<uuid::Uuid> {
        let mut open_task = None;
        let colors = BoardColors::new(ui.visuals().dark_mode);
        colors.apply(ui);
        ui.label(RichText::new("Daily journal").size(26.0).strong());
        ui.label(
            RichText::new("Your thoughts, progress, and the little things worth remembering.")
                .color(colors.muted),
        );
        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Previous day").clicked()
                && let Some(date) = self.date.pred_opt().filter(|d| d.year() >= 1)
            {
                self.select(date);
            }
            if ui.button("Next day").clicked()
                && let Some(date) = self.date.succ_opt().filter(|d| d.year() <= 9999)
            {
                self.select(date);
            }
            if ui.button("Today").clicked() {
                self.select(Local::now().date_naive());
            }
            let label = ui.label("Log date");
            let input = ui
                .add(
                    egui::TextEdit::singleline(&mut self.date_input)
                        .desired_width(100.0)
                        .hint_text("YYYY-MM-DD")
                        .margin(egui::vec2(9.0, 7.0)),
                )
                .labelled_by(label.id);
            let enter = (input.has_focus() || input.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Open date").clicked() || enter {
                if let Ok(date) = NaiveDate::parse_from_str(&self.date_input, "%Y-%m-%d")
                    && (1..=9999).contains(&date.year())
                    && date.to_string() == self.date_input
                {
                    self.select(date);
                } else {
                    self.invalid_date = true;
                }
            }
            let mut picked = None;
            let calendar_button = ui.button("Calendar");
            if calendar_button.clicked()
                && !egui::Popup::is_id_open(
                    ui.ctx(),
                    egui::Popup::default_response_id(&calendar_button),
                )
            {
                self.calendar_month = Some(self.date.with_day(1).unwrap());
            }
            egui::Popup::from_toggle_button_response(&calendar_button)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .gap(6.0)
                .frame(
                    egui::Frame::popup(ui.style())
                        .fill(colors.surface)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(12)
                        .inner_margin(14),
                )
                .show(|ui| {
                    let month = self
                        .calendar_month
                        .get_or_insert(self.date.with_day(1).unwrap());
                    picked = calendar::show(ui, month, self.date, |day| {
                        let key = day.to_string();
                        self.drafts
                            .get(&key)
                            .map(|d| !d.text.is_empty())
                            .unwrap_or_else(|| snapshot.state.daily_logs.contains_key(&key))
                    });
                    if picked.is_some() {
                        ui.close();
                    }
                });
            if let Some(day) = picked {
                self.select(day);
                calendar_button.request_focus();
            }
        });
        if self.invalid_date {
            ui.colored_label(
                ui.visuals().error_fg_color,
                "Enter a valid date as YYYY-MM-DD.",
            );
        }
        ui.add_space(8.0);
        let date_key = self.date.to_string();
        let mut text = self
            .drafts
            .get(&date_key)
            .map(|d| d.text.clone())
            .or_else(|| snapshot.state.daily_logs.get(&date_key).cloned())
            .unwrap_or_default();
        let before = text.clone();
        let mut mention_requested = false;
        let mut cursor = text.chars().count()..text.chars().count();
        egui::Frame::new().fill(colors.surface).stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(12).inner_margin(18).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(self.date.format("%A, %B %-d, %Y").to_string()).size(18.0).strong());
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.preview, false, "Write");
                    ui.selectable_value(&mut self.preview, true, "Preview");
                    ui.label(RichText::new("Markdown supported").size(12.0).color(colors.muted));
                    mention_requested = ui.add_enabled(!self.preview, egui::Button::new("Mention task")).clicked();
                    ui.push_id(self.date, |ui| copy_button(ui, "Copy log", &text));
                });
                ui.separator();
                let height = (ui.available_height() - 75.0).max(120.0);
                egui::ScrollArea::vertical().id_salt(("daily_log", self.date)).max_height(height)
                    .show(ui, |ui| {
                        if self.preview {
                            ui.set_min_height(height);
                            if text.is_empty() {
                                ui.label(RichText::new("Write a little about your day to see it here.").color(colors.muted));
                            } else {
                                open_task = preview::show(ui, &text, &snapshot.state.boards);
                            }
                        } else {
                            let response = ui.add_sized([ui.available_width(), height],
                                egui::TextEdit::multiline(&mut text).id_salt(("log_text", self.date))
                                    .desired_width(f32::INFINITY).hint_text("What happened today?\n\nWrite in Markdown. Type @ to mention a task.")
                                    .margin(egui::vec2(12.0, 12.0)));
                            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, ui.is_enabled(), "Daily log"));
                            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), response.id) {
                                if let Some(range) = self.cursor.take() { state.cursor.set_char_range(Some(range)); }
                                if let Some(range) = state.cursor.char_range() {
                                    let range = range.as_sorted_char_range();
                                    cursor = range.start.0..range.end.0;
                                }
                                state.store(ui.ctx(), response.id);
                            }
                            if std::mem::take(&mut self.focus_editor) { response.request_focus(); }
                            if response.changed() && response.has_focus() && self.mention.is_none() {
                                self.mention = MentionPicker::at_cursor(&text, cursor.clone())
                                    .filter(|picker| Some(picker.start()) != self.dismissed_mention);
                            }
                        }
                    });
                ui.add_space(4.0);
                if snapshot.error.is_some() {
                    ui.colored_label(ui.visuals().error_fg_color, "Log not saved — use Retry saving above.");
                } else if text != before || self.drafts.contains_key(&date_key) {
                    ui.colored_label(BLUE, "Saving…");
                } else {
                    ui.label(RichText::new("Saved on this device").size(12.0).color(colors.muted));
                }
            });
        if mention_requested {
            self.mention = Some(MentionPicker::new(cursor, String::new()));
        }
        if let Some(picker) = &mut self.mention {
            let result = picker.show(ui.ctx(), &snapshot.state.boards);
            if result.close && result.insert.is_none() {
                self.dismissed_mention = Some(picker.start());
            }
            if let Some((range, replacement)) = result.insert {
                let start = text
                    .char_indices()
                    .nth(range.start)
                    .map_or(text.len(), |(i, _)| i);
                let end = text
                    .char_indices()
                    .nth(range.end)
                    .map_or(text.len(), |(i, _)| i);
                text.replace_range(start..end, &replacement);
                self.cursor = Some(egui::text::CCursorRange::one(egui::text::CCursor::new(
                    range.start + replacement.chars().count(),
                )));
            }
            if result.close {
                self.mention = None;
                self.focus_editor = true;
            }
        }
        if text != before {
            self.drafts.insert(date_key, Draft { text });
        }
        if !self.drafts.is_empty() && snapshot.error.is_none() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        open_task
    }

    /// Run on every page so switching pages cannot strand an in-flight draft.
    pub(super) fn flush(&mut self, snapshot: &Snapshot, commands: &mut Vec<Command>) {
        if snapshot.error.is_some() {
            // A preceding command may have failed before this save was applied.
            // Keep the draft and resubmit it once Retry saving succeeds.
            self.in_flight = None;
            return;
        }
        // Snapshots arrive asynchronously. Even an edit that matches an older
        // snapshot must wait for its own durable save acknowledgement.
        if let Some(pending) = &self.in_flight {
            if snapshot.saved_log_edit != Some(pending.id) {
                return;
            }
            if self
                .drafts
                .get(&pending.date)
                .is_some_and(|d| d.text == pending.text)
            {
                self.drafts.remove(&pending.date);
            }
            self.in_flight = None;
        }
        if let Some((date, draft)) = self.drafts.first_key_value() {
            let pending = PendingSave {
                id: uuid::Uuid::new_v4(),
                date: date.clone(),
                text: draft.text.clone(),
            };
            commands.push(Command::SaveDailyLog {
                date: pending.date.clone(),
                markdown: pending.text.clone(),
                edit_id: Some(pending.id),
            });
            self.in_flight = Some(pending);
        }
    }
}
