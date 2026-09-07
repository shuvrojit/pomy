use super::boards::{BLUE, BoardColors};
use crate::Command;
use eframe::egui::{self, Color32, RichText};
use pomy_core::Task;

pub(super) struct TaskEditor {
    draft: Task,
    focus_title: bool,
    preview: bool,
}

impl TaskEditor {
    pub(super) fn new(task: &Task) -> Self {
        Self {
            draft: task.clone(),
            focus_title: true,
            preview: false,
        }
    }

    /// Returns true when the editor can be dismissed.
    pub(super) fn show(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) -> bool {
        let colors = BoardColors::new(ctx.global_style().visuals.dark_mode);
        let mut cancel = false;
        let mut save = false;
        // Consume the shortcut before the multiline field can insert a newline.
        let keyboard_save =
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let modal = egui::Modal::new(egui::Id::new("task_editor"))
            .frame(egui::Frame::new()
                .fill(colors.surface)
                .stroke(egui::Stroke::new(1.0, colors.border))
                .corner_radius(16)
                .inner_margin(24))
            .show(ctx, |ui| {
                colors.apply(ui);
                ui.set_width(560.0_f32.min(ctx.content_rect().width() - 80.0).max(240.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Edit task").size(24.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close = ui.add(egui::Button::new("×").min_size(egui::vec2(32.0, 32.0)));
                        close.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Close task editor"));
                        cancel = close.on_hover_text("Cancel editing").clicked();
                    });
                });
                ui.label(RichText::new("A little detail makes it easier to get started.").color(colors.muted));
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .id_salt("task_editor_body")
                    .max_height((ctx.content_rect().height() - 220.0).clamp(100.0, 460.0))
                    .show(ui, |ui| {
                        let label = ui.label(RichText::new("Title").strong());
                        let title = ui.add(egui::TextEdit::singleline(&mut self.draft.title)
                            .hint_text("What needs to get done?")
                            .desired_width(f32::INFINITY)
                            .margin(egui::vec2(12.0, 10.0)))
                            .labelled_by(label.id);
                        if std::mem::take(&mut self.focus_title) {
                            title.request_focus();
                        }
                        if self.draft.title.trim().is_empty() {
                            ui.colored_label(ui.visuals().error_fg_color, "Give this task a title.");
                        }
                        ui.add_space(6.0);
                        let label = ui.label(RichText::new("Description (Markdown)").strong());
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.preview, false, "Write");
                            ui.selectable_value(&mut self.preview, true, "Preview");
                            ui.label(RichText::new("Optional").size(11.0).color(colors.muted));
                        });
                        egui::ScrollArea::vertical()
                            .id_salt("task_description")
                            .max_height(150.0)
                            .show(ui, |ui| {
                                if self.preview {
                                    egui::Frame::new().fill(colors.card)
                                        .stroke(egui::Stroke::new(1.0, colors.border))
                                        .corner_radius(7).inner_margin(12)
                                        .show(ui, |ui| {
                                            ui.set_min_size(egui::vec2(ui.available_width(), 90.0));
                                            if self.draft.description.trim().is_empty() {
                                                ui.label(RichText::new("Your description preview will appear here.").color(colors.muted));
                                            } else {
                                                super::markdown(ui, &self.draft.description);
                                            }
                                        });
                                    return;
                                }
                                ui.add(egui::TextEdit::multiline(&mut self.draft.description)
                                    .hint_text("Add notes, links, or a few steps to follow…")
                                    .desired_rows(5)
                                    .desired_width(f32::INFINITY)
                                    .margin(egui::vec2(12.0, 10.0)))
                                    .labelled_by(label.id);
                            });
                        ui.add_space(6.0);
                        let label = ui.label(RichText::new("Estimate in minutes").strong());
                        ui.horizontal(|ui| {
                            ui.add_sized([92.0, 36.0], egui::DragValue::new(&mut self.draft.estimate_minutes)
                                .range(0..=100_000).suffix(" min"))
                                .labelled_by(label.id);
                            ui.label(RichText::new("0 means no estimate").size(12.0).color(colors.muted));
                        });
                    });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    let shortcut = if cfg!(target_os = "macos") { "⌘ Enter to save" } else { "Ctrl + Enter to save" };
                    ui.label(RichText::new(shortcut).size(11.0).color(colors.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        save = ui.add_enabled(!self.draft.title.trim().is_empty(),
                            egui::Button::new(RichText::new("Save task").color(Color32::WHITE))
                                .fill(BLUE).min_size(egui::vec2(110.0, 38.0)))
                            .clicked();
                        cancel |= ui.add(egui::Button::new("Cancel").min_size(egui::vec2(80.0, 38.0))).clicked();
                    });
                });
            });
        // Backdrop clicks never discard a draft. Explicit close, Cancel, and Esc do.
        cancel |= modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        save |= keyboard_save && !self.draft.title.trim().is_empty();
        if save {
            commands.push(Command::EditTask {
                id: self.draft.id,
                title: self.draft.title.clone(),
                description: self.draft.description.clone(),
                estimate: self.draft.estimate_minutes,
            });
        }
        save || cancel
    }
}
