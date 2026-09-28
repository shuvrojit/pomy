use crate::{Command, Snapshot};
use eframe::egui::{self, Color32, RichText};
use pomy_core::ApplicationLabels;

pub(super) struct ApplicationLabelsEditor {
    application: String,
    class: String,
    tags: String,
    saving: bool,
}

impl ApplicationLabelsEditor {
    pub(super) fn new(application: String, labels: ApplicationLabels) -> Self {
        Self {
            application,
            class: labels.class.unwrap_or_default(),
            tags: labels.tags.join(", "),
            saving: false,
        }
    }

    /// Returns true when the editor has been dismissed.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) -> bool {
        let desired = parse_labels(&self.class, &self.tags);
        if self.saving
            && snapshot.error.is_none()
            && desired.as_ref().is_ok_and(|labels| {
                snapshot
                    .state
                    .application_labels
                    .get(&self.application)
                    .cloned()
                    .unwrap_or_default()
                    == *labels
            })
        {
            return true;
        }
        let waiting = self.saving && snapshot.error.is_none();
        let editable = !self.saving && snapshot.error.is_none();
        let colors =
            super::super::history::charts::Colors::new(ctx.global_style().visuals.dark_mode);
        let mut cancel = false;
        let mut save = false;
        let keyboard_save =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
        let modal = egui::Modal::new(egui::Id::new("application_labels_editor"))
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(16)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                colors.apply(ui);
                ui.set_width(520.0_f32.min(ctx.content_rect().width() - 80.0).max(240.0));
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [(ui.available_width() - 32.0 - ui.spacing().item_spacing.x).max(1.0), 32.0],
                        egui::Label::new(
                            RichText::new(format!("Classify {}", self.application))
                                .size(22.0)
                                .strong(),
                        )
                        .truncate()
                        .halign(egui::Align::Min),
                    )
                    .on_hover_text(&self.application);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close = ui
                            .add_enabled(!waiting, egui::Button::new("×").min_size(egui::vec2(32.0, 32.0)))
                            .on_hover_text(if self.saving { "Close editor; unsaved changes stay in memory" } else { "Cancel editing" });
                        close.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !waiting, "Close application labels editor"));
                        cancel = close.clicked();
                    });
                });
                ui.label(
                    RichText::new("Labels apply to all past and future activity for this application.")
                        .size(12.0)
                        .color(colors.muted),
                );
                ui.add_space(10.0);
                egui::ScrollArea::vertical()
                    .id_salt("application_labels_body")
                    .max_height((ctx.content_rect().height() - 200.0).clamp(100.0, 420.0))
                    .show(ui, |ui| {
                        if let Some(error) = &snapshot.error {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                RichText::new("Changes not saved").strong(),
                            )
                            .on_hover_text(error);
                            ui.label("Pomy couldn't write to storage. Your labels are still in memory; retry to save them.");
                        }
                        ui.add_enabled_ui(editable, |ui| {
                            let class_label = ui.label(RichText::new("Class").strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.class)
                                    .hint_text("e.g. Communication")
                                    .desired_width(f32::INFINITY),
                            )
                            .labelled_by(class_label.id);
                            let suggestions: std::collections::BTreeMap<_, _> = snapshot
                                .state
                                .application_labels
                                .values()
                                .filter_map(|labels| labels.class.as_deref())
                                .map(|name| (name.to_lowercase(), name.to_owned()))
                                .collect();
                            if !suggestions.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Existing:").size(11.0).color(colors.muted));
                                    for suggestion in suggestions.values().take(10) {
                                        if ui.small_button(suggestion).clicked() {
                                            self.class = suggestion.clone();
                                        }
                                    }
                                });
                            }
                            ui.add_space(6.0);
                            let tags_label = ui.label(RichText::new("Tags").strong());
                            ui.add(
                                egui::TextEdit::singleline(&mut self.tags)
                                    .hint_text("comma-separated, e.g. writing, research")
                                    .desired_width(f32::INFINITY),
                            )
                            .labelled_by(tags_label.id);
                            ui.label(
                                RichText::new("Leave both fields empty to remove this application's labels.")
                                    .size(11.0)
                                    .color(colors.muted),
                            );
                        });
                        if let Err(error) = parse_labels(&self.class, &self.tags) {
                            ui.colored_label(ui.visuals().error_fg_color, error);
                        }
                    });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if waiting { "Saving…" } else { "Ctrl + Enter to save" })
                        .size(11.0)
                        .color(colors.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let retry = snapshot.error.is_some();
                        let can_save = retry || (editable && desired.is_ok());
                        let clicked = ui
                            .add_enabled(
                                can_save,
                                egui::Button::new(RichText::new(if retry { "Retry save" } else { "Save labels" }).color(Color32::WHITE))
                                    .fill(egui::Color32::from_rgb(68, 116, 190))
                                    .min_size(egui::vec2(110.0, 38.0)),
                            )
                            .clicked();
                        if clicked && retry {
                            commands.push(Command::RetrySave);
                        } else {
                            save = clicked;
                        }
                        cancel |= ui
                            .add_enabled(!waiting, egui::Button::new(if self.saving { "Close" } else { "Cancel" }))
                            .clicked();
                    });
                });
            });
        cancel |= !waiting
            && modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        save |= keyboard_save && editable && desired.is_ok();
        if save && let Ok(labels) = parse_labels(&self.class, &self.tags) {
            commands.push(Command::SetApplicationLabels {
                application: self.application.clone(),
                labels,
            });
            self.saving = true;
        }
        cancel
    }
}

fn parse_labels(class: &str, tags: &str) -> Result<ApplicationLabels, String> {
    ApplicationLabels::new(class, tags.split(',').map(str::to_owned).collect())
}
