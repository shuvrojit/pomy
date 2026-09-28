use super::{Command, Page, Snapshot, UiState, history};
use eframe::egui::{self, Color32, RichText};
mod options;
pub(super) use options::NameEditor;

impl UiState {
    pub(super) fn boards(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        let colors = BoardColors::new(ui.visuals().dark_mode);
        colors.apply(ui);
        let book = &snapshot.state.boards;
        if self
            .board
            .and_then(|id| book.board(id))
            .is_none_or(|b| b.archived)
        {
            self.board = book.boards.iter().rev().find(|b| !b.archived).map(|b| b.id);
        }
        let board = self.board.and_then(|id| book.board(id));
        let title_width = (ui.available_width() - 145.0).max(120.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(title_width);
                ui.label(
                    RichText::new("WORKSPACE / PROJECTS")
                        .size(10.0)
                        .color(colors.muted),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            board.map_or("A place for your projects.", |b| b.name.as_str()),
                        )
                        .size(26.0)
                        .strong()
                        .color(colors.text),
                    )
                    .truncate(),
                );
                if let Some(board) = board {
                    let tasks: usize = board
                        .columns
                        .iter()
                        .map(|c| book.tasks_in(c.id).len())
                        .sum();
                    let completed: usize = board
                        .columns
                        .iter()
                        .filter(|c| c.role == pomy_core::ColumnRole::Done)
                        .map(|c| book.tasks_in(c.id).len())
                        .sum();
                    ui.label(
                        RichText::new(format!("{tasks} tasks  ·  {completed} completed"))
                            .size(12.0)
                            .color(colors.muted),
                    );
                } else {
                    ui.label(
                        RichText::new("A little structure for your next big idea.")
                            .size(12.0)
                            .color(colors.muted),
                    );
                }
            });
            if primary_button(ui, "Create a board").clicked() {
                self.open_board_composer();
            }
        });
        ui.add_space(18.0);
        ui.horizontal_wrapped(|ui| {
            for board in book.boards.iter().filter(|b| !b.archived) {
                if ui
                    .selectable_value(&mut self.board, Some(board.id), &board.name)
                    .clicked()
                {
                    self.search.clear();
                }
            }
            ui.menu_button("Archived", |ui| {
                ui.strong("Archived boards and tasks");
                let mut any = false;
                for board in book.boards.iter().filter(|b| b.archived) {
                    any = true;
                    if ui
                        .button(format!("Restore board: {}", board.name))
                        .clicked()
                    {
                        commands.push(Command::ArchiveBoard {
                            id: board.id,
                            archived: false,
                        });
                        self.board = Some(board.id);
                        ui.close();
                    }
                }
                for task in book.tasks.values().filter(|t| t.archived) {
                    any = true;
                    if ui.button(format!("Restore task: {}", task.title)).clicked() {
                        commands.push(Command::ArchiveTask {
                            id: task.id,
                            archived: false,
                        });
                        ui.close();
                    }
                }
                if !any {
                    ui.label("Nothing archived yet.");
                }
            });
        });
        if board.is_some() {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 245.0).max(100.0);
                let previous = self.search.clone();
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Search across boards…")
                        .desired_width(width)
                        .margin(egui::vec2(12.0, 10.0)),
                );
                response.widget_info(|| {
                    let mut info = egui::WidgetInfo::text_edit(
                        true,
                        &previous,
                        &self.search,
                        "Search across boards…",
                    );
                    info.label = Some("Search tasks".into());
                    info
                });
                if ui
                    .add_enabled(!self.search.is_empty(), egui::Button::new("Clear search"))
                    .clicked()
                {
                    self.search.clear();
                }
                if let Some(board) = self.board.and_then(|id| book.board(id)) {
                    self.board_options(ui, board, commands);
                }
            });
        }
        if !self.search.trim().is_empty() {
            let matches = book.search(self.search.trim());
            ui.add_space(18.0);
            if matches.is_empty() {
                egui::Frame::new().fill(colors.surface).corner_radius(12).inner_margin(24).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.heading("No tasks found");
                    ui.label("Try a different title or description, or clear the search to return to your board.");
                });
            } else {
                ui.heading("Search results");
                ui.label(
                    RichText::new(format!(
                        "{} matching tasks across your boards",
                        matches.len()
                    ))
                    .size(12.0)
                    .color(colors.muted),
                );
                let columns = (ui.available_width() / 280.0).floor().clamp(1.0, 3.0) as usize;
                for row in matches.chunks(columns) {
                    ui.columns(columns, |uis| {
                        for (ui, task) in uis.iter_mut().zip(row) {
                            if let Some(board) = book.board(task.board_id)
                                && let Some(column) =
                                    board.columns.iter().find(|c| c.id == task.column_id)
                            {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("{} / {}", board.name, column.name))
                                            .size(11.0)
                                            .color(colors.muted),
                                    )
                                    .truncate(),
                                );
                            }
                            self.task_card(ui, snapshot, task, commands);
                        }
                    });
                }
            }
            return;
        }
        let Some(board) = self.board.and_then(|id| book.board(id)) else {
            ui.add_space(32.0);
            egui::Frame::new()
                .fill(colors.surface)
                .stroke(egui::Stroke::new(1.0, colors.border))
                .corner_radius(14)
                .inner_margin(28)
                .show(ui, |ui| {
                    ui.set_min_width((ui.available_width() - 1.0).max(0.0));
                    ui.add_space(24.0);
                    ui.heading("Your next project starts here");
                    ui.label("Create a board, add a few tasks, and focus on one at a time.");
                    ui.add_space(24.0);
                });
            return;
        };
        ui.add_space(18.0);
        ui.label(
            RichText::new("Drag cards to move or reorder them. Press Esc to cancel.")
                .size(11.0)
                .color(colors.muted),
        );
        ui.add_space(4.0);
        self.board_lanes(ui, snapshot, board, &colors, commands);
        if let Some(source) = egui::DragAndDrop::payload::<uuid::Uuid>(ui.ctx())
            && let Some(task) = book.task(*source)
            && let Some(pointer) = ui.ctx().pointer_interact_pos()
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            egui::Area::new(egui::Id::new("task_drag_preview"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(pointer + egui::vec2(14.0, 14.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(colors.card)
                        .stroke(egui::Stroke::new(1.5, BLUE))
                        .corner_radius(10)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_max_width(220.0);
                            ui.label(RichText::new(&task.title).strong().color(colors.text));
                            ui.label(
                                RichText::new("Release to place · Esc to cancel")
                                    .size(11.0)
                                    .color(colors.muted),
                            );
                        });
                });
        }
    }
}

impl UiState {
    pub(super) fn open_board_composer(&mut self) {
        self.page = Page::Boards;
        self.board_composer_open = true;
        self.focus_board_name = true;
        if self.board_creation_pending.is_none() {
            self.board_name.clear();
        }
        self.board_name_invalid = false;
    }

    pub(super) fn board_composer(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        // A new board may already be in memory when its storage write fails.
        // Distinguish it from same-named boards and wait for durable storage.
        let created = self.board_creation_pending.as_ref().and_then(|before| {
            snapshot
                .state
                .boards
                .boards
                .iter()
                .find(|board| !before.contains(&board.id) && board.name == self.board_name.trim())
                .map(|board| board.id)
        });
        if let Some(id) = created
            && snapshot.error.is_none()
        {
            self.board = Some(id);
            self.search.clear();
            self.board_creation_pending = None;
            self.board_creation_retry_needed = false;
            self.board_composer_open = false;
            self.board_name.clear();
        }
        if self.board_creation_pending.is_some() && created.is_none() {
            if snapshot.error.is_some() {
                self.board_creation_retry_needed = true;
            } else if std::mem::take(&mut self.board_creation_retry_needed) {
                // Recover a request rejected before it ran, even when the user
                // resolves the storage error after closing this dialog.
                commands.push(Command::AddBoard(self.board_name.clone()));
            }
        }
        if !self.board_composer_open {
            return;
        }
        let saving = self.board_creation_pending.is_some();
        let waiting = saving && snapshot.error.is_none();
        let mut submit = false;
        let mut cancel = false;
        let mut retry = false;
        let colors = BoardColors::new(ui.visuals().dark_mode);
        let modal = egui::Modal::new(egui::Id::new("create_board"))
            .frame(
                egui::Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(16)
                    .inner_margin(24),
            )
            .show(ui.ctx(), |ui| {
                colors.apply(ui);
                ui.set_width((ui.ctx().content_rect().width() - 80.0).clamp(240.0, 440.0));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("New board").size(24.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close = ui.add_enabled(
                            !waiting,
                            egui::Button::new("×").min_size(egui::vec2(32.0, 32.0)),
                        );
                        close.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                !waiting,
                                "Close board dialog",
                            )
                        });
                        cancel = close
                            .on_hover_text(if saving {
                                "Close; the pending board stays available for retry"
                            } else {
                                "Cancel creating this board"
                            })
                            .clicked();
                    });
                });
                ui.label(
                    RichText::new("Keep a project’s tasks together in one place.")
                        .color(colors.muted),
                );
                ui.add_space(12.0);
                let label = ui.label(RichText::new("Board name").strong());
                let name = ui
                    .add_enabled_ui(!saving, |ui| {
                        ui.add_sized(
                            [ui.available_width(), 44.0],
                            egui::TextEdit::singleline(&mut self.board_name)
                                .hint_text("e.g. Website launch")
                                .desired_width(f32::INFINITY)
                                .margin(egui::vec2(12.0, 12.0)),
                        )
                        .labelled_by(label.id)
                    })
                    .inner;
                if std::mem::take(&mut self.focus_board_name) {
                    name.request_focus();
                }
                let enter = (name.has_focus() || name.lost_focus())
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let valid = !self.board_name.trim().is_empty();
                if enter && !valid {
                    name.request_focus();
                    self.board_name_invalid = true;
                }
                if valid {
                    self.board_name_invalid = false;
                }
                if self.board_name_invalid {
                    ui.colored_label(ui.visuals().error_fg_color, "Give your board a name.");
                } else {
                    ui.label(
                        RichText::new("You can change the name later.")
                            .size(12.0)
                            .color(colors.muted),
                    );
                }
                if snapshot.error.is_some() {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        RichText::new("Board not saved").strong(),
                    );
                    ui.label(
                        RichText::new("Your name is kept here. Retry when storage is available.")
                            .size(12.0)
                            .color(colors.muted),
                    );
                }
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(colors.card)
                    .corner_radius(8)
                    .inner_margin(12)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Starts with three columns")
                                .size(12.0)
                                .color(colors.muted),
                        );
                        ui.horizontal(|ui| {
                            let width =
                                (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
                            for (label, color) in [
                                ("Todo", colors.muted),
                                ("In Progress", BLUE),
                                ("Done", Color32::from_rgb(52, 180, 137)),
                            ] {
                                ui.allocate_ui(egui::vec2(width, 22.0), |ui| {
                                    ui.horizontal(|ui| {
                                        let (dot, _) = ui.allocate_exact_size(
                                            egui::vec2(8.0, 8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dot.center(), 3.0, color);
                                        ui.label(label);
                                    });
                                });
                            }
                        });
                    });
                ui.add_space(12.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if waiting {
                            "Creating…"
                        } else {
                            "Enter to create"
                        })
                        .size(11.0)
                        .color(colors.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if snapshot.error.is_some() {
                            retry = primary_button(ui, "Retry board save").clicked();
                        } else {
                            ui.add_enabled_ui(valid && !saving, |ui| {
                                let clicked = primary_button(ui, "Create board").clicked();
                                submit = valid && !saving && (clicked || enter);
                            });
                        }
                        cancel |= ui
                            .add_enabled(
                                !waiting,
                                egui::Button::new(if saving { "Close" } else { "Cancel" })
                                    .min_size(egui::vec2(80.0, 36.0)),
                            )
                            .clicked();
                    });
                });
            });
        if submit {
            self.board_creation_pending =
                Some(snapshot.state.boards.boards.iter().map(|b| b.id).collect());
            commands.push(Command::AddBoard(self.board_name.clone()));
        }
        if retry {
            commands.push(Command::RetrySave);
        }
        cancel |= !waiting
            && modal.is_top_modal
            && !modal.any_popup_open
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if cancel {
            self.board_composer_open = false;
            if self.board_creation_pending.is_none() {
                self.board_name.clear();
            }
        }
    }
}

pub(super) const BLUE: Color32 = Color32::from_rgb(49, 137, 245);

pub(super) struct BoardColors {
    pub(super) surface: Color32,
    pub(super) card: Color32,
    pub(super) border: Color32,
    pub(super) text: Color32,
    pub(super) muted: Color32,
    selected: Color32,
}

impl BoardColors {
    pub(super) fn new(dark: bool) -> Self {
        if dark {
            Self {
                surface: Color32::from_rgb(32, 34, 38),
                card: Color32::from_rgb(41, 44, 49),
                border: Color32::from_rgb(54, 58, 65),
                text: Color32::from_rgb(237, 239, 243),
                muted: Color32::from_rgb(155, 161, 173),
                selected: Color32::from_rgb(38, 61, 88),
            }
        } else {
            Self {
                surface: Color32::from_rgb(239, 241, 245),
                card: Color32::WHITE,
                border: Color32::from_rgb(224, 228, 235),
                text: Color32::from_rgb(38, 42, 49),
                muted: Color32::from_rgb(113, 119, 131),
                selected: Color32::from_rgb(227, 238, 253),
            }
        }
    }

    pub(super) fn apply(&self, ui: &mut egui::Ui) {
        let style = ui.style_mut();
        style.spacing.item_spacing = egui::vec2(10.0, 10.0);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style.visuals.override_text_color = Some(self.text);
        style.visuals.weak_text_color = Some(self.muted);
        style.visuals.selection.bg_fill = self.selected;
        style.visuals.selection.stroke = egui::Stroke::new(1.0, self.text);
        style.visuals.text_edit_bg_color = Some(self.card);
        for widget in [
            &mut style.visuals.widgets.inactive,
            &mut style.visuals.widgets.hovered,
            &mut style.visuals.widgets.active,
        ] {
            widget.corner_radius = egui::CornerRadius::same(7);
            widget.bg_stroke = egui::Stroke::new(1.0, self.border);
        }
        style.visuals.widgets.inactive.bg_fill = self.card;
        style.visuals.widgets.inactive.weak_bg_fill = self.card;
        style.visuals.widgets.hovered.bg_fill = self.selected;
        style.visuals.widgets.hovered.weak_bg_fill = self.selected;
    }
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(Color32::WHITE))
            .fill(BLUE)
            .corner_radius(8)
            .min_size(egui::vec2(0.0, 36.0)),
    )
}

impl UiState {
    fn board_options(
        &mut self,
        ui: &mut egui::Ui,
        board: &pomy_core::Board,
        commands: &mut Vec<Command>,
    ) {
        let colors = BoardColors::new(ui.visuals().dark_mode);
        let response = ui.button("Board options");
        egui::Popup::menu(&response)
            .frame(options::menu_frame(ui, &colors))
            .show(|ui| {
                options::menu_header(ui, &colors, &board.name, "Board actions");
                if options::menu_action(ui, "Rename board", true).clicked() {
                    self.board_name_editor = Some(NameEditor::board(board));
                    ui.close();
                }
                if options::menu_action(ui, "Add column", true).clicked() {
                    self.board_name_editor = Some(NameEditor::new_column(board));
                    ui.close();
                }
                ui.separator();
                if options::menu_action(ui, "Archive board", true)
                    .on_hover_text(
                        "Hide this board and its tasks. Restore it from Archived at any time.",
                    )
                    .clicked()
                {
                    commands.push(Command::ArchiveBoard {
                        id: board.id,
                        archived: true,
                    });
                    ui.close();
                }
            });
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Board options")
        });
        response.on_hover_text("Board options");
    }
}

impl UiState {
    fn column_options(
        &mut self,
        ui: &mut egui::Ui,
        board: &pomy_core::Board,
        column: &pomy_core::Column,
        column_index: usize,
        commands: &mut Vec<Command>,
    ) {
        let colors = BoardColors::new(ui.visuals().dark_mode);
        let response = ui.add(egui::Button::new("…").min_size(egui::vec2(28.0, 28.0)));
        egui::Popup::menu(&response)
            .frame(options::menu_frame(ui, &colors))
            .show(|ui| {
                options::menu_header(ui, &colors, &column.name,
                    &format!("Column {} of {}", column_index + 1, board.columns.len()));
                if options::menu_action(ui, "Add task", true).clicked() {
                    self.task_composer = Some(column.id);
                    self.task_title.clear();
                    self.focus_task_title = true;
                    ui.close();
                }
                if options::menu_action(ui, "Rename column", true).clicked() {
                    self.board_name_editor = Some(NameEditor::column(column));
                    ui.close();
                }
                ui.separator();
                if options::menu_action(ui, "Move column left", column_index > 0)
                    .on_disabled_hover_text("Already the first column.").clicked() {
                    commands.push(Command::ReorderColumn { board: board.id, id: column.id, position: column_index - 1 });
                    ui.close();
                }
                if options::menu_action(ui, "Move column right", column_index + 1 < board.columns.len())
                    .on_disabled_hover_text("Already the last column.").clicked() {
                    commands.push(Command::ReorderColumn { board: board.id, id: column.id, position: column_index + 1 });
                    ui.close();
                }
                ui.separator();
                let reason = if column.role != pomy_core::ColumnRole::Custom {
                    Some("Default columns cannot be removed.")
                } else if !column.task_ids.is_empty() {
                    Some("Move all tasks out before removing.")
                } else {
                    None
                };
                let remove = ui.scope(|ui| {
                        ui.visuals_mut().override_text_color = Some(if reason.is_none() {
                            ui.visuals().error_fg_color
                        } else {
                            colors.muted
                        });
                    options::menu_action(ui, "Remove column", reason.is_none())
                }).inner;
                if remove.clicked() {
                    commands.push(Command::RemoveColumn(column.id));
                    ui.close();
                }
                if let Some(reason) = reason {
                    ui.label(RichText::new(reason).size(12.0).color(colors.muted))
                        .on_hover_text("Custom columns must be empty, including archived tasks. Restore archived tasks to move them.");
                }
            });
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                true,
                format!("Options for {}", column.name),
            )
        });
        response.on_hover_text(format!("Options for {}", column.name));
    }
}

impl UiState {
    fn task_options(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        task: &pomy_core::Task,
        commands: &mut Vec<Command>,
    ) {
        let book = &snapshot.state.boards;
        let response = ui
            .menu_button("…", |ui| {
                if ui.button("Add time").clicked() {
                    self.manual_time = Some(super::manual_time::ManualTimeEditor::new(task));
                    ui.close();
                }
                ui.separator();
                let visible = book.tasks_in(task.column_id);
                let index = visible.iter().position(|t| t.id == task.id).unwrap_or(0);
                for (label, neighbor) in [
                    (
                        "Move task up",
                        index.checked_sub(1).and_then(|i| visible.get(i)),
                    ),
                    ("Move task down", visible.get(index + 1)),
                ] {
                    if ui
                        .add_enabled(neighbor.is_some(), egui::Button::new(label))
                        .clicked()
                        && let Some(neighbor) = neighbor
                    {
                        let position = book
                            .board(task.board_id)
                            .unwrap()
                            .columns
                            .iter()
                            .find(|c| c.id == task.column_id)
                            .unwrap()
                            .task_ids
                            .iter()
                            .position(|id| *id == neighbor.id)
                            .unwrap();
                        commands.push(Command::MoveTask {
                            id: task.id,
                            column: task.column_id,
                            position,
                        });
                        ui.close();
                    }
                }
                for board in book.boards.iter().filter(|b| !b.archived) {
                    ui.menu_button(&board.name, |ui| {
                        for column in &board.columns {
                            if ui.button(&column.name).clicked() {
                                commands.push(Command::MoveTask {
                                    id: task.id,
                                    column: column.id,
                                    position: usize::MAX,
                                });
                                ui.close();
                            }
                        }
                    });
                }
                if ui.button("Archive task").clicked() {
                    commands.push(Command::ArchiveTask {
                        id: task.id,
                        archived: true,
                    });
                    ui.close();
                }
            })
            .response;
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Task options")
        });
        response.on_hover_text("Task options");
    }
}

impl UiState {
    fn board_lanes(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        board: &pomy_core::Board,
        colors: &BoardColors,
        commands: &mut Vec<Command>,
    ) {
        let book = &snapshot.state.boards;
        let gap = 16.0;
        let count = board.columns.len().max(1) as f32;
        let lane_width = ((ui.available_width() - gap * (count - 1.0)) / count).max(252.0);
        let lane_height = (ui.clip_rect().bottom() - ui.cursor().top() - 20.0).max(270.0);
        egui::ScrollArea::horizontal()
            .id_salt("board_lanes")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.horizontal_top(|ui| {
                    for (column_index, column) in board.columns.iter().enumerate() {
                        ui.push_id(column.id, |ui| {
                            // egui paints drop zones using their parent widget colors.
                            ui.visuals_mut().widgets.inactive.bg_fill = colors.surface;
                            ui.visuals_mut().widgets.active.bg_fill = colors.selected;
                            ui.visuals_mut().widgets.active.bg_stroke =
                                egui::Stroke::new(2.0, BLUE);
                            let frame = egui::Frame::new()
                                .fill(colors.surface)
                                .stroke(egui::Stroke::new(1.0, colors.border))
                                .corner_radius(12)
                                .inner_margin(12);
                            let (_, dropped) = ui.dnd_drop_zone::<uuid::Uuid, _>(frame, |ui| {
                                ui.set_width(lane_width - 26.0);
                                ui.set_min_height(lane_height - 26.0);
                                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                    ui.visuals_mut().widgets.inactive.bg_fill = colors.card;
                                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 12.0);
                                    let tasks = book.tasks_in(column.id);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().button_padding = egui::vec2(6.0, 4.0);
                                        let width = (ui.available_width() - 66.0).max(70.0);
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(width, 28.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                let (dot, _) = ui.allocate_exact_size(
                                                    egui::vec2(8.0, 8.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().circle_filled(
                                                    dot.center(),
                                                    4.0,
                                                    column_color(column.role),
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&column.name)
                                                            .size(13.0)
                                                            .strong(),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(&column.name);
                                            },
                                        );
                                        ui.label(
                                            RichText::new(tasks.len().to_string())
                                                .size(12.0)
                                                .color(colors.muted),
                                        );
                                        self.column_options(
                                            ui,
                                            board,
                                            column,
                                            column_index,
                                            commands,
                                        );
                                    });
                                    if tasks.is_empty() && self.task_composer != Some(column.id) {
                                        egui::Frame::new()
                                            .inner_margin(egui::Margin {
                                                left: 8,
                                                right: 8,
                                                top: 28,
                                                bottom: 24,
                                            })
                                            .show(ui, |ui| {
                                                ui.set_min_width(ui.available_width());
                                                ui.label(
                                                    RichText::new(match column.role {
                                                        pomy_core::ColumnRole::Todo => {
                                                            "What would you like to work on?"
                                                        }
                                                        pomy_core::ColumnRole::InProgress => {
                                                            "One task at a time."
                                                        }
                                                        pomy_core::ColumnRole::Done => {
                                                            "Small wins will collect here."
                                                        }
                                                        pomy_core::ColumnRole::Custom => {
                                                            "Room for the next step."
                                                        }
                                                    })
                                                    .size(12.0)
                                                    .color(colors.muted),
                                                );
                                            });
                                    }
                                    for task in tasks {
                                        let response = self.task_card(ui, snapshot, task, commands);
                                        let below = ui
                                            .input(|i| i.pointer.interact_pos())
                                            .is_some_and(|pos| pos.y > response.rect.center().y);
                                        if response
                                            .dnd_hover_payload::<uuid::Uuid>()
                                            .is_some_and(|source| *source != task.id)
                                        {
                                            let y = if below {
                                                response.rect.bottom() + 4.0
                                            } else {
                                                response.rect.top() - 4.0
                                            };
                                            ui.painter().hline(
                                                response.rect.x_range(),
                                                y,
                                                egui::Stroke::new(3.0, BLUE),
                                            );
                                        }
                                        if let Some(source) =
                                            response.dnd_release_payload::<uuid::Uuid>()
                                            && *source != task.id
                                        {
                                            let mut position = column
                                                .task_ids
                                                .iter()
                                                .position(|id| *id == task.id)
                                                .unwrap_or(0);
                                            if below {
                                                position += 1;
                                            }
                                            if column
                                                .task_ids
                                                .iter()
                                                .position(|id| id == source.as_ref())
                                                .is_some_and(|old| old < position)
                                            {
                                                position -= 1;
                                            }
                                            commands.push(Command::MoveTask {
                                                id: *source,
                                                column: column.id,
                                                position,
                                            });
                                        }
                                    }
                                    self.column_composer(ui, column, colors, commands);
                                });
                            });
                            if let Some(id) = dropped {
                                commands.push(Command::MoveTask {
                                    id: *id,
                                    column: column.id,
                                    position: usize::MAX,
                                });
                            }
                        });
                    }
                });
            });
    }

    fn column_composer(
        &mut self,
        ui: &mut egui::Ui,
        column: &pomy_core::Column,
        colors: &BoardColors,
        commands: &mut Vec<Command>,
    ) {
        if self.task_composer != Some(column.id) {
            let response = ui.add_sized(
                [ui.available_width(), 34.0],
                egui::Button::new(RichText::new("+  Add task").color(colors.muted)).frame(false),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    format!("Add task to {}", column.name),
                )
            });
            if response.clicked() {
                self.task_composer = Some(column.id);
                self.task_title.clear();
                self.focus_task_title = true;
            }
            return;
        }
        egui::Frame::new()
            .fill(colors.card)
            .stroke(egui::Stroke::new(1.0, BLUE))
            .corner_radius(10)
            .inner_margin(10)
            .show(ui, |ui| {
                let label = ui.label(RichText::new("Task title").size(11.0).color(colors.muted));
                let title = ui
                    .add(
                        egui::TextEdit::singleline(&mut self.task_title)
                            .id(egui::Id::new(("new_task_title", column.id)))
                            .hint_text("What needs to get done?")
                            .desired_width(f32::INFINITY)
                            .margin(egui::vec2(8.0, 10.0)),
                    )
                    .labelled_by(label.id);
                if std::mem::take(&mut self.focus_task_title) {
                    title.request_focus();
                    title.scroll_to_me(None);
                }
                let editing = title.has_focus() || title.lost_focus();
                let enter = editing && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let escape = editing && ui.input(|i| i.key_pressed(egui::Key::Escape));
                let valid = !self.task_title.trim().is_empty();
                if enter && !valid {
                    title.request_focus();
                }
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(valid, |ui| {
                        let clicked = primary_button(ui, "Add task").clicked();
                        if valid && (clicked || enter) {
                            commands.push(Command::AddTaskToColumn {
                                column: column.id,
                                title: std::mem::take(&mut self.task_title),
                            });
                            self.focus_task_title = true;
                        }
                    });
                    if ui.button("Cancel").clicked() || escape {
                        self.task_composer = None;
                        self.task_title.clear();
                    }
                });
            });
    }

    fn task_card(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        task: &pomy_core::Task,
        commands: &mut Vec<Command>,
    ) -> egui::Response {
        let colors = BoardColors::new(ui.visuals().dark_mode);
        let focused = snapshot
            .state
            .timer
            .selected_target()
            .is_some_and(|t| t.task_id == Some(task.id));
        ui.push_id(task.id, |ui| {
            let response = ui
                .scope_builder(
                    egui::UiBuilder::new()
                        .id_salt("task_drag")
                        .sense(egui::Sense::drag()),
                    |ui| {
                        ui.style_mut().interaction.selectable_labels = false;
                        if egui::DragAndDrop::payload::<uuid::Uuid>(ui.ctx())
                            .is_some_and(|source| *source == task.id)
                        {
                            ui.multiply_opacity(0.45);
                        }
                        egui::Frame::new()
                            .fill(colors.card)
                            .stroke(egui::Stroke::new(1.0, colors.border))
                            .corner_radius(10)
                            .inner_margin(12)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 10.0);
                                ui.horizontal_top(|ui| {
                                    let (grip, _) = ui.allocate_exact_size(
                                        egui::vec2(10.0, 18.0),
                                        egui::Sense::hover(),
                                    );
                                    for x in [2.0, 7.0] {
                                        for y in [4.0, 9.0, 14.0] {
                                            ui.painter().circle_filled(
                                                grip.min + egui::vec2(x, y),
                                                1.3,
                                                colors.muted,
                                            );
                                        }
                                    }
                                    let title_width = (ui.available_width() - 32.0).max(80.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(title_width, 20.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&task.title).size(14.0).strong(),
                                                )
                                                .wrap(),
                                            );
                                        },
                                    );
                                    ui.scope(|ui| {
                                        ui.spacing_mut().button_padding = egui::vec2(5.0, 2.0);
                                        self.task_options(ui, snapshot, task, commands);
                                    });
                                });
                                if !task.description.trim().is_empty() {
                                    let line = task
                                        .description
                                        .lines()
                                        .find(|line| !line.trim().is_empty())
                                        .unwrap_or_default();
                                    let mut preview: String = line.chars().take(100).collect();
                                    if line.chars().count() > 100 {
                                        preview.push('…');
                                    }
                                    ui.label(RichText::new(preview).size(12.0).color(colors.muted));
                                }
                                let actual: u64 = snapshot
                                    .history
                                    .iter()
                                    .map(|s| s.time_for_task(task.id))
                                    .sum::<u64>()
                                    + snapshot
                                        .state
                                        .timer
                                        .session()
                                        .map(|s| s.time_for_task(task.id))
                                        .unwrap_or(0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} min estimate",
                                            task.estimate_minutes
                                        ))
                                        .size(11.0)
                                        .color(colors.muted),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "{} focused",
                                            history::duration(actual)
                                        ))
                                        .size(11.0)
                                        .color(if focused { BLUE } else { colors.muted }),
                                    );
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Focus")
                                                    .size(12.0)
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(BLUE),
                                        )
                                        .clicked()
                                    {
                                        commands.push(Command::FocusTask(task.id));
                                        self.page = Page::Timer;
                                    }
                                    if ui.button(RichText::new("Edit").size(12.0)).clicked() {
                                        self.editor =
                                            Some(super::task_editor::TaskEditor::new(task));
                                    }
                                    if ui.button(RichText::new("Add time").size(12.0)).clicked() {
                                        self.manual_time =
                                            Some(super::manual_time::ManualTimeEditor::new(task));
                                    }
                                    if let Some(done) = snapshot
                                        .state
                                        .boards
                                        .role_column(task.board_id, pomy_core::ColumnRole::Done)
                                        && done != task.column_id
                                        && ui.button(RichText::new("Complete").size(12.0)).clicked()
                                    {
                                        commands.push(Command::MoveTask {
                                            id: task.id,
                                            column: done,
                                            position: usize::MAX,
                                        });
                                    }
                                });
                            })
                            .response
                    },
                )
                .response;
            let focus_outline =
                super::motion::amount(ui.ctx(), response.id.with("task_focus_outline"), focused);
            let hover_outline = super::motion::amount(
                ui.ctx(),
                response.id.with("task_hover_outline"),
                response.hovered() && !focused,
            );
            let outline = focus_outline.max(hover_outline * 0.45);
            if outline > 0.0 {
                ui.painter().rect_stroke(
                    response.rect.shrink(0.5),
                    10,
                    egui::Stroke::new(
                        1.0 + focus_outline * 0.4 + hover_outline * 0.2,
                        colors.border.lerp_to_gamma(BLUE, outline),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            response.dnd_set_drag_payload(task.id);
            response.on_hover_cursor(egui::CursorIcon::Grab)
        })
        .inner
    }
}

fn column_color(role: pomy_core::ColumnRole) -> Color32 {
    match role {
        pomy_core::ColumnRole::Todo => Color32::from_rgb(148, 155, 169),
        pomy_core::ColumnRole::InProgress => BLUE,
        pomy_core::ColumnRole::Done => Color32::from_rgb(62, 179, 130),
        pomy_core::ColumnRole::Custom => Color32::from_rgb(167, 126, 224),
    }
}
