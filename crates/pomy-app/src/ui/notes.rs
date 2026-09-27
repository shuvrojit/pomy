use super::boards::{BLUE, BoardColors};
use super::copy_button;
use crate::{Command, Snapshot};
use eframe::egui::{self, RichText};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Default)]
pub(super) struct NotesView {
    drafts: BTreeMap<Uuid, String>,
    in_flight: Option<PendingSave>,
    editor: Option<Editor>,
    search: String,
}

struct PendingSave {
    edit_id: Uuid,
    note: Uuid,
    text: String,
}

struct Editor {
    id: Uuid,
    focus: bool,
}

impl NotesView {
    pub(super) fn is_open(&self) -> bool {
        self.editor.is_some()
    }

    pub(super) fn open_quick_note(&mut self) {
        if let Some(editor) = &mut self.editor {
            editor.focus = true;
        } else {
            self.open(Uuid::new_v4());
        }
    }

    fn open(&mut self, id: Uuid) {
        self.editor = Some(Editor { id, focus: true });
    }

    pub(super) fn show_list(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot) -> Option<Uuid> {
        let colors = BoardColors::new(ui.visuals().dark_mode);
        colors.apply(ui);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Quick notes").size(26.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Quick note").color(egui::Color32::WHITE))
                            .fill(BLUE),
                    )
                    .clicked()
                {
                    self.open_quick_note();
                }
            });
        });
        ui.label(
            RichText::new("A place for ideas, reminders, and everything in between.")
                .color(colors.muted),
        );
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            let input = ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text("Search notes…")
                    .desired_width((ui.available_width() - 135.0).max(120.0))
                    .margin(egui::vec2(10.0, 8.0)),
            );
            input.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search notes")
            });
            if !self.search.is_empty() && ui.button("Clear search").clicked() {
                self.search.clear();
            }
        });
        ui.add_space(8.0);
        let mut ids: Vec<_> = snapshot
            .state
            .quick_notes
            .keys()
            .chain(self.drafts.keys())
            .copied()
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.sort_by_key(|id| {
            std::cmp::Reverse(
                snapshot
                    .state
                    .quick_notes
                    .get(id)
                    .map_or(i64::MAX, |note| note.updated_at_ms),
            )
        });
        let empty = ids.is_empty();
        let query = self.search.trim().to_lowercase();
        ids.retain(|id| {
            self.drafts
                .get(id)
                .map(String::as_str)
                .or_else(|| {
                    snapshot
                        .state
                        .quick_notes
                        .get(id)
                        .map(|note| note.markdown.as_str())
                })
                .unwrap_or_default()
                .to_lowercase()
                .contains(&query)
        });
        if empty {
            egui::Frame::new().fill(colors.surface).corner_radius(12).inner_margin(24).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Catch a thought before it slips away.").size(18.0).strong());
                ui.label(RichText::new("Start a quick note here or from Pomy’s tray menu. Notes save automatically on this device.").color(colors.muted));
            });
        } else if ids.is_empty() {
            ui.label(RichText::new("No notes match your search.").color(colors.muted));
        }
        let mut picked = None;
        let mut delete = None;
        for id in ids {
            let saved = snapshot.state.quick_notes.get(&id);
            let text = self
                .drafts
                .get(&id)
                .map(String::as_str)
                .or_else(|| saved.map(|n| n.markdown.as_str()))
                .unwrap_or_default();
            egui::Frame::new()
                .fill(colors.surface)
                .stroke(egui::Stroke::new(1.0, colors.border))
                .corner_radius(12)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let title = title(text);
                        ui.allocate_ui_with_layout(
                            egui::vec2((ui.available_width() - 176.0).max(80.0), 34.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&title).size(17.0).strong(),
                                        )
                                        .wrap_mode(egui::TextWrapMode::Truncate)
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    picked = Some(id);
                                }
                            },
                        );
                        ui.push_id(id, |ui| {
                            let response = copy_button(ui, "Copy", text);
                            response.widget_info(|| {
                                egui::WidgetInfo::labeled(
                                    egui::WidgetType::Button,
                                    response.enabled(),
                                    format!("Copy note: {title}"),
                                )
                            });
                        });
                        let response = ui.add_enabled(
                            !self.drafts.contains_key(&id) && snapshot.error.is_none(),
                            egui::Button::new("Delete"),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                response.enabled(),
                                format!("Delete note: {title}"),
                            )
                        });
                        if response.clicked() {
                            delete = Some(id);
                        }
                    });
                    if let Some(note) = saved
                        && let Some(date) =
                            chrono::DateTime::from_timestamp_millis(note.updated_at_ms)
                    {
                        ui.label(
                            RichText::new(format!(
                                "Updated {}",
                                date.with_timezone(&chrono::Local)
                                    .format("%b %-d, %Y · %H:%M")
                            ))
                            .size(11.0)
                            .color(colors.muted),
                        );
                    }
                    let excerpt: String = text
                        .lines()
                        .skip(1)
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(160)
                        .collect();
                    if !excerpt.is_empty() {
                        ui.label(RichText::new(excerpt).color(colors.muted));
                    }
                });
        }
        if let Some(id) = picked {
            self.open(id);
        }
        delete
    }

    pub(super) fn show_editor(
        &mut self,
        ctx: &egui::Context,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let id = editor.id;
        let mut text = self
            .drafts
            .get(&id)
            .cloned()
            .or_else(|| {
                snapshot
                    .state
                    .quick_notes
                    .get(&id)
                    .map(|n| n.markdown.clone())
            })
            .unwrap_or_default();
        let before = text.clone();
        let colors = BoardColors::new(ctx.global_style().visuals.dark_mode);
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("quick_note_editor"))
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(16)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                colors.apply(ui);
                ui.set_width((ctx.content_rect().width() - 80.0).clamp(240.0, 560.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Quick note").size(24.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button = ui.button("×");
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                "Close quick note",
                            )
                        });
                        close = button.clicked();
                    });
                });
                ui.label(
                    RichText::new("Capture a thought. Find it later in Notes.").color(colors.muted),
                );
                ui.add_space(8.0);
                let height = (ctx.content_rect().height() - 300.0).clamp(100.0, 300.0);
                egui::ScrollArea::vertical()
                    .id_salt("quick_note_text_scroll")
                    .max_height(height)
                    .show(ui, |ui| {
                        let response = ui.add_sized(
                            [ui.available_width(), height],
                            egui::TextEdit::multiline(&mut text)
                                .id_salt(("quick_note", id))
                                .desired_width(f32::INFINITY)
                                .hint_text("What’s on your mind?\n\nMarkdown supported.")
                                .margin(egui::vec2(12.0, 12.0)),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::TextEdit,
                                true,
                                "Quick note text",
                            )
                        });
                        // Wayland recreates the egui context when showing the
                        // window. The old context may have consumed our focus
                        // request in its closing frame; focus once in each new
                        // context without stealing subsequent Tab navigation.
                        let first_frame = ui.data_mut(|data| {
                            let key = egui::Id::new(("quick_note_focused", id));
                            let first = !data.get_temp::<bool>(key).unwrap_or(false);
                            data.insert_temp(key, true);
                            first
                        });
                        if std::mem::take(&mut editor.focus) || first_frame {
                            response.request_focus();
                        }
                    });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if snapshot.error.is_some() {
                        ui.colored_label(ui.visuals().error_fg_color, "Note not saved");
                        if ui.button("Retry note save").clicked() {
                            commands.push(Command::RetrySave);
                        }
                    } else if text != before || self.drafts.contains_key(&id) {
                        ui.label(RichText::new("Saving…").color(BLUE));
                    } else if snapshot.state.quick_notes.contains_key(&id) {
                        ui.label(
                            RichText::new("Saved on this device")
                                .size(12.0)
                                .color(colors.muted),
                        );
                    } else {
                        ui.label(
                            RichText::new("Saves as you type")
                                .size(12.0)
                                .color(colors.muted),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close |= ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Done").color(egui::Color32::WHITE),
                                )
                                .fill(BLUE)
                                .min_size(egui::vec2(86.0, 36.0)),
                            )
                            .clicked();
                        ui.push_id(id, |ui| {
                            copy_button(ui, "Copy note", &text);
                        });
                    });
                });
            });
        if text != before {
            self.drafts.insert(id, text);
        }
        close |= modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if close {
            self.editor = None;
        }
        if !self.drafts.is_empty() && snapshot.error.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub(super) fn flush(&mut self, snapshot: &Snapshot, commands: &mut Vec<Command>) {
        if snapshot.error.is_some() {
            self.in_flight = None;
            return;
        }
        if let Some(pending) = &self.in_flight {
            if snapshot.saved_note_edit != Some(pending.edit_id) {
                return;
            }
            if self.drafts.get(&pending.note) == Some(&pending.text) {
                self.drafts.remove(&pending.note);
            }
            self.in_flight = None;
        }
        if let Some((&note, text)) = self.drafts.first_key_value() {
            let pending = PendingSave {
                edit_id: Uuid::new_v4(),
                note,
                text: text.clone(),
            };
            commands.push(Command::SaveQuickNote {
                id: note,
                markdown: pending.text.clone(),
                edit_id: Some(pending.edit_id),
            });
            self.in_flight = Some(pending);
        }
    }
}

fn title(text: &str) -> String {
    let first = text
        .lines()
        .find(|s| !s.trim().is_empty())
        .unwrap_or("Untitled note");
    let title = first.trim_start_matches('#').trim();
    if title.is_empty() {
        "Untitled note".into()
    } else {
        title.chars().take(80).collect()
    }
}
