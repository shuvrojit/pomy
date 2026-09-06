use super::{Command, Page, Snapshot, UiState, history};
use eframe::egui::{self, Color32, RichText};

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
                let width = (ui.available_width() - 110.0).max(100.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text("Search across boards…")
                        .desired_width(width)
                        .margin(egui::vec2(12.0, 10.0)),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, "Search tasks")
                });
                if ui
                    .add_enabled(!self.search.is_empty(), egui::Button::new("Clear search"))
                    .clicked()
                {
                    self.search.clear();
                }
            });
        }
        if !self.search.trim().is_empty() {
            for task in book.search(self.search.trim()) {
                ui.push_id(task.id, |ui| self.task_card(ui, snapshot, task, commands));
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
        ui.add_space(12.0);
        ui.menu_button("Board options", |ui| {
            if self
                .board_edit
                .as_ref()
                .is_none_or(|(id, _)| *id != board.id)
            {
                self.board_edit = Some((board.id, board.name.clone()));
            }
            let name = &mut self.board_edit.as_mut().unwrap().1;
            let label = ui.label("Rename board");
            ui.text_edit_singleline(name).labelled_by(label.id);
            if ui.button("Save board name").clicked() {
                commands.push(Command::RenameBoard {
                    id: board.id,
                    name: name.clone(),
                });
                ui.close();
            }
            let label = ui.label("New column");
            ui.text_edit_singleline(&mut self.column_name)
                .labelled_by(label.id);
            if ui.button("Add column").clicked() {
                commands.push(Command::AddColumn {
                    board: board.id,
                    name: std::mem::take(&mut self.column_name),
                });
                ui.close();
            }
            if ui.button("Archive board").clicked() {
                commands.push(Command::ArchiveBoard {
                    id: board.id,
                    archived: true,
                });
                ui.close();
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label("Task title");
            ui.text_edit_singleline(&mut self.task_title)
                .labelled_by(label.id);
            if ui
                .add_enabled(
                    !self.task_title.trim().is_empty(),
                    egui::Button::new("Add task"),
                )
                .clicked()
            {
                commands.push(Command::AddTask {
                    board: board.id,
                    title: std::mem::take(&mut self.task_title),
                });
            }
        });
        ui.separator();
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for (column_index, column) in board.columns.iter().enumerate() {
                    ui.push_id(column.id, |ui| {
                        let (_, dropped) = ui.dnd_drop_zone::<uuid::Uuid, _>(
                            egui::Frame::group(ui.style()),
                            |ui| {
                                ui.set_width(230.0);
                                ui.vertical(|ui| {
                                    ui.strong(&column.name);
                                    ui.menu_button("Column options", |ui| {
                                        let name = self
                                            .column_edits
                                            .entry(column.id)
                                            .or_insert_with(|| column.name.clone());
                                        ui.text_edit_singleline(name);
                                        if ui.button("Rename column").clicked() {
                                            commands.push(Command::RenameColumn {
                                                id: column.id,
                                                name: name.clone(),
                                            });
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                column_index > 0,
                                                egui::Button::new("Move column left"),
                                            )
                                            .clicked()
                                        {
                                            commands.push(Command::ReorderColumn {
                                                board: board.id,
                                                id: column.id,
                                                position: column_index - 1,
                                            });
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                column_index + 1 < board.columns.len(),
                                                egui::Button::new("Move column right"),
                                            )
                                            .clicked()
                                        {
                                            commands.push(Command::ReorderColumn {
                                                board: board.id,
                                                id: column.id,
                                                position: column_index + 1,
                                            });
                                            ui.close();
                                        }
                                        if ui
                                            .add_enabled(
                                                column.role == pomy_core::ColumnRole::Custom
                                                    && column.task_ids.is_empty(),
                                                egui::Button::new("Remove empty column"),
                                            )
                                            .clicked()
                                        {
                                            commands.push(Command::RemoveColumn(column.id));
                                            ui.close();
                                        }
                                    });
                                    for task in book.tasks_in(column.id) {
                                        let response = ui
                                            .scope(|ui| {
                                                self.task_card(ui, snapshot, task, commands)
                                            })
                                            .response;
                                        if let Some(source) =
                                            response.dnd_release_payload::<uuid::Uuid>()
                                        {
                                            let mut position = column
                                                .task_ids
                                                .iter()
                                                .position(|id| *id == task.id)
                                                .unwrap_or(0);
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
                                    ui.add_space(40.0);
                                });
                            },
                        );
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
    fn task_card(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        task: &pomy_core::Task,
        commands: &mut Vec<Command>,
    ) {
        let book = &snapshot.state.boards;
        ui.push_id(task.id, |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(210.0);
                ui.dnd_drag_source(egui::Id::new(("task_drag", task.id)), task.id, |ui| {
                    ui.label(RichText::new(&task.title).strong())
                        .on_hover_text("Drag the title to move this task");
                });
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
                ui.small(format!(
                    "{} focused / {} min estimated",
                    history::duration(actual),
                    task.estimate_minutes
                ));
                ui.horizontal(|ui| {
                    if ui.small_button("Focus").clicked() {
                        commands.push(Command::FocusTask(task.id));
                        self.page = Page::Timer;
                    }
                    if ui.small_button("Edit").clicked() {
                        self.editor = Some(task.clone());
                    }
                    if let Some(done) = book.role_column(task.board_id, pomy_core::ColumnRole::Done)
                        && done != task.column_id
                        && ui.small_button("Complete").clicked()
                    {
                        commands.push(Command::MoveTask {
                            id: task.id,
                            column: done,
                            position: usize::MAX,
                        });
                    }
                });
                ui.menu_button("Move / archive", |ui| {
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
                });
            });
        });
    }
}

impl UiState {
    pub(super) fn open_board_composer(&mut self) {
        self.page = Page::Boards;
        self.board_composer_open = true;
        self.focus_board_name = true;
        self.board_name.clear();
    }

    pub(super) fn board_composer(&mut self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        if !self.board_composer_open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("create_board")).show(ui.ctx(), |ui| {
            let colors = BoardColors::new(ui.visuals().dark_mode);
            colors.apply(ui);
            ui.set_width(360.0_f32.min(ui.ctx().content_rect().width() - 64.0));
            ui.heading("A fresh space for your work");
            ui.label("Give your board a name. You can change it later.");
            ui.add_space(10.0);
            let label = ui.label("Board name");
            let name = ui
                .add(
                    egui::TextEdit::singleline(&mut self.board_name)
                        .hint_text("e.g. Work, Study, Personal")
                        .desired_width(f32::INFINITY)
                        .margin(egui::vec2(12.0, 10.0)),
                )
                .labelled_by(label.id);
            if std::mem::take(&mut self.focus_board_name) {
                name.request_focus();
            }
            let enter = (name.has_focus() || name.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let valid = !self.board_name.trim().is_empty();
            if enter && !valid {
                name.request_focus();
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(valid, |ui| {
                    submit = valid && (primary_button(ui, "Create board").clicked() || enter);
                });
                cancel = ui.button("Cancel").clicked();
            });
        });
        if submit && !self.board_name.trim().is_empty() {
            commands.push(Command::AddBoard(std::mem::take(&mut self.board_name)));
            self.board = None;
            self.search.clear();
        }
        if submit || cancel || modal.should_close() {
            self.board_composer_open = false;
            self.board_name.clear();
        }
    }
}

const BLUE: Color32 = Color32::from_rgb(49, 137, 245);

struct BoardColors {
    surface: Color32,
    card: Color32,
    border: Color32,
    text: Color32,
    muted: Color32,
    selected: Color32,
}

impl BoardColors {
    fn new(dark: bool) -> Self {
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

    fn apply(&self, ui: &mut egui::Ui) {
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
