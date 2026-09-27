use super::{BoardColors, primary_button};
use crate::{Command, Snapshot};
use eframe::egui::{self, RichText};

pub(super) fn menu_frame(ui: &egui::Ui, colors: &BoardColors) -> egui::Frame {
    egui::Frame::popup(ui.style())
        .fill(colors.surface)
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(12)
        .inner_margin(10)
}

pub(super) fn menu_header(ui: &mut egui::Ui, colors: &BoardColors, name: &str, detail: &str) {
    colors.apply(ui);
    ui.set_width(240.0);
    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
    ui.add(egui::Label::new(RichText::new(name).size(16.0).strong()).truncate())
        .on_hover_text(name);
    ui.label(RichText::new(detail).size(12.0).color(colors.muted));
    ui.add_space(4.0);
    ui.separator();
}

pub(super) fn menu_action(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let response = ui.add_enabled(
        enabled,
        egui::Button::new(label)
            .right_text("")
            .frame(false)
            .min_size(egui::vec2(ui.available_width(), 36.0)),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    response
}

pub(in crate::ui) struct NameEditor {
    target: NameTarget,
    name: String,
    focus: bool,
    invalid: bool,
    saving: bool,
    original: String,
}

enum NameTarget {
    Board(uuid::Uuid),
    Column(uuid::Uuid),
    NewColumn {
        board: uuid::Uuid,
        before: Vec<uuid::Uuid>,
    },
}

impl NameEditor {
    pub(in crate::ui) fn board(board: &pomy_core::Board) -> Self {
        Self::new(NameTarget::Board(board.id), board.name.clone())
    }

    pub(in crate::ui) fn column(column: &pomy_core::Column) -> Self {
        Self::new(NameTarget::Column(column.id), column.name.clone())
    }

    pub(in crate::ui) fn new_column(board: &pomy_core::Board) -> Self {
        Self::new(
            NameTarget::NewColumn {
                board: board.id,
                before: board.columns.iter().map(|c| c.id).collect(),
            },
            String::new(),
        )
    }

    fn new(target: NameTarget, name: String) -> Self {
        Self {
            target,
            original: name.clone(),
            name,
            focus: true,
            invalid: false,
            saving: false,
        }
    }

    fn applied(&self, snapshot: &Snapshot) -> bool {
        let book = &snapshot.state.boards;
        match &self.target {
            NameTarget::Board(id) => book.board(*id).is_some_and(|b| b.name == self.name.trim()),
            NameTarget::Column(id) => book
                .boards
                .iter()
                .flat_map(|b| &b.columns)
                .any(|c| c.id == *id && c.name == self.name.trim()),
            NameTarget::NewColumn { board, before } => book.board(*board).is_some_and(|b| {
                b.columns
                    .iter()
                    .any(|c| !before.contains(&c.id) && c.name == self.name.trim())
            }),
        }
    }

    fn command(&self) -> Command {
        match self.target {
            NameTarget::Board(id) => Command::RenameBoard {
                id,
                name: self.name.clone(),
            },
            NameTarget::Column(id) => Command::RenameColumn {
                id,
                name: self.name.clone(),
            },
            NameTarget::NewColumn { board, .. } => Command::AddColumn {
                board,
                name: self.name.clone(),
            },
        }
    }

    pub(in crate::ui) fn show(
        &mut self,
        ctx: &egui::Context,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) -> bool {
        let applied = self.applied(snapshot);
        if self.saving && applied && snapshot.error.is_none() {
            return true;
        }
        let waiting = self.saving && snapshot.error.is_none();
        let editable = !self.saving && snapshot.error.is_none();
        let colors = BoardColors::new(ctx.global_style().visuals.dark_mode);
        let mut close = false;
        let mut save = false;
        let mut retry = false;
        let (title, label, detail, action) = match self.target {
            NameTarget::Board(_) => (
                "Rename board",
                "Board name",
                "Give your project a clear, recognizable name.",
                "Save name",
            ),
            NameTarget::Column(_) => (
                "Rename column",
                "Column name",
                "Change the label. Tasks and the column’s role stay the same.",
                "Save name",
            ),
            NameTarget::NewColumn { .. } => (
                "Add column",
                "Column name",
                "Add a stage for your project’s tasks.",
                "Create column",
            ),
        };
        let modal = egui::Modal::new(egui::Id::new("board_name_editor"))
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(16)
                    .inner_margin(24),
            )
            .show(ctx, |ui| {
                colors.apply(ui);
                ui.set_width((ctx.content_rect().width() - 80.0).clamp(240.0, 400.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(title).size(24.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let response = ui.add_enabled(!waiting, egui::Button::new("×"));
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                !waiting,
                                "Close name editor",
                            )
                        });
                        close = response.clicked();
                    });
                });
                ui.label(RichText::new(detail).color(colors.muted));
                ui.add_space(8.0);
                let label = ui.strong(label);
                let input = ui
                    .add_enabled_ui(editable, |ui| {
                        ui.add_sized(
                            [ui.available_width(), 44.0],
                            egui::TextEdit::singleline(&mut self.name)
                                .desired_width(f32::INFINITY)
                                .margin(egui::vec2(12.0, 12.0)),
                        )
                    })
                    .inner
                    .labelled_by(label.id);
                if std::mem::take(&mut self.focus) {
                    input.request_focus();
                }
                let valid = !self.name.trim().is_empty();
                let changed = self.name.trim() != self.original;
                let enter = (input.has_focus() || input.lost_focus())
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if valid {
                    self.invalid = false;
                } else if input.changed() || enter {
                    self.invalid = true;
                }
                if self.invalid {
                    ui.colored_label(ui.visuals().error_fg_color, "Enter a name to continue.");
                }
                if enter && !valid {
                    input.request_focus();
                }
                save = editable && valid && changed && enter;
                if let Some(error) = &snapshot.error {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        RichText::new("Name not saved").strong(),
                    )
                    .on_hover_text(error);
                    ui.label(
                        RichText::new("Your name is kept here. Retry when storage is available.")
                            .size(12.0)
                            .color(colors.muted),
                    );
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if waiting {
                            "Saving…"
                        } else {
                            "Enter to save"
                        })
                        .size(11.0)
                        .color(colors.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if snapshot.error.is_some() {
                            retry = primary_button(ui, "Retry name save").clicked();
                        } else {
                            save |= ui
                                .add_enabled_ui(editable && valid && changed, |ui| {
                                    primary_button(ui, action)
                                })
                                .inner
                                .clicked();
                        }
                        close |= ui
                            .add_enabled(
                                !waiting,
                                egui::Button::new(if self.saving { "Close" } else { "Cancel" })
                                    .min_size(egui::vec2(80.0, 36.0)),
                            )
                            .clicked();
                    });
                });
            });
        close |= !waiting
            && modal.is_top_modal
            && !modal.any_popup_open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if save {
            commands.push(self.command());
            self.saving = true;
        }
        if retry {
            commands.push(Command::RetrySave);
            // A different failed write may have blocked this request before it ran.
            if self.saving && !applied {
                commands.push(self.command());
            }
        }
        close
    }
}
