use crate::{Command, Snapshot};
use eframe::egui::{self, Color32, RichText, Vec2};
use pomy_core::{Mode, Phase, Theme};
mod history;
mod settings;

const ACCENT: Color32 = Color32::from_rgb(190, 76, 49);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Timer,
    Boards,
    History,
    Settings,
}

#[derive(Default)]
pub struct UiState {
    pub page: Page,
    pub desktop_status: Vec<(String, String)>,
    board_name: String,
    task_title: String,
    board: Option<uuid::Uuid>,
    editor: Option<pomy_core::Task>,
    preferences: Option<pomy_core::Preferences>,
    saved_preferences: Option<pomy_core::Preferences>,
    schedule: Option<pomy_core::TimerSettings>,
    saved_schedule: Option<pomy_core::TimerSettings>,
    history: history::HistoryView,
    confirmation: Option<(String, Command)>,
    search: String,
    column_name: String,
    board_edit: Option<(uuid::Uuid, String)>,
    column_edits: std::collections::BTreeMap<uuid::Uuid, String>,
}

impl UiState {
    pub fn open_settings(&mut self) {
        self.page = Page::Settings;
        self.preferences = None;
        self.schedule = None;
    }
    pub fn show(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot) -> Vec<Command> {
        let mut commands = Vec::new();
        ui.ctx().set_theme(match snapshot.state.preferences.theme {
            Theme::System => egui::ThemePreference::System,
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
        });
        ui.ctx().global_style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            style.spacing.button_padding = egui::vec2(14.0, 8.0);
            style.visuals.selection.bg_fill = ACCENT;
        });
        let background = if ui.visuals().dark_mode {
            Color32::from_rgb(27, 29, 30)
        } else {
            Color32::from_rgb(247, 246, 242)
        };
        egui::Panel::left("navigation")
            .exact_size(165.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(background).inner_margin(18))
            .show(ui, |ui| {
                ui.add_space(14.0);
                ui.label(RichText::new("pomy").size(32.0).strong().color(ACCENT));
                ui.label(RichText::new("One task at a time.").small().weak());
                ui.add_space(36.0);
                for (page, label) in [
                    (Page::Timer, "Timer"),
                    (Page::Boards, "Boards"),
                    (Page::History, "History"),
                    (Page::Settings, "Settings"),
                ] {
                    if ui
                        .add_sized(
                            [125.0, 38.0],
                            egui::Button::new(label).selected(self.page == page),
                        )
                        .clicked()
                    {
                        self.page = page;
                        self.preferences = None;
                        self.schedule = None;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(RichText::new("Stored on this device").small().weak());
                    ui.label(RichText::new("POMY  /  0.1").small().weak());
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(background).inner_margin(24))
            .show(ui, |ui| {
                if let Some(error) = &snapshot.error {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.colored_label(Color32::from_rgb(225, 95, 75), error);
                        if ui.button("Retry saving").clicked() {
                            commands.push(Command::RetrySave);
                        }
                    });
                }
                if let Some(notice) = &snapshot.notice {
                    ui.colored_label(ACCENT, notice);
                }
                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    Page::Timer => self.timer(ui, snapshot, &mut commands),
                    Page::Boards => self.boards(ui, snapshot, &mut commands),
                    Page::History => self.history.show(ui, snapshot, &mut commands),
                    Page::Settings => self.settings(ui, snapshot, &mut commands),
                });
            });
        if let Some(task) = &mut self.editor {
            let mut close = false;
            egui::Window::new("Edit task")
                .collapsible(false)
                .default_width(480.0)
                .show(ui.ctx(), |ui| {
                    let label = ui.label("Title");
                    ui.text_edit_singleline(&mut task.title)
                        .labelled_by(label.id);
                    let label = ui.label("Description (Markdown)");
                    ui.add(
                        egui::TextEdit::multiline(&mut task.description)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                    ui.horizontal(|ui| {
                        ui.label("Estimate in minutes");
                        ui.add(egui::DragValue::new(&mut task.estimate_minutes).range(0..=100_000));
                    });
                    ui.collapsing("Preview", |ui| markdown(ui, &task.description));
                    ui.horizontal(|ui| {
                        if ui.button("Save task").clicked() {
                            commands.push(Command::EditTask {
                                id: task.id,
                                title: task.title.clone(),
                                description: task.description.clone(),
                                estimate: task.estimate_minutes,
                            });
                            close = true;
                        }
                        if ui.button("Cancel").clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.editor = None;
            }
        }
        if let Some((message, action)) = &self.confirmation {
            let mut close = false;
            egui::Modal::new(egui::Id::new("confirm_action")).show(ui.ctx(), |ui| {
                ui.set_max_width(420.0);
                ui.heading("Confirm this action");
                ui.label(message);
                ui.horizontal(|ui| {
                    if ui.button("Confirm deletion").clicked() {
                        commands.push(action.clone());
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
            if close {
                self.confirmation = None;
                self.preferences = None;
                self.schedule = None;
            }
        }
        commands
    }
    fn boards(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot, commands: &mut Vec<Command>) {
        ui.heading("A place for your projects.");
        ui.horizontal(|ui| {
            let label = ui.label("Board name");
            ui.text_edit_singleline(&mut self.board_name)
                .labelled_by(label.id);
            if ui
                .add_enabled(
                    !self.board_name.trim().is_empty(),
                    egui::Button::new("Create board"),
                )
                .clicked()
            {
                commands.push(Command::AddBoard(std::mem::take(&mut self.board_name)));
                self.board = None;
            }
        });
        let book = &snapshot.state.boards;
        ui.collapsing("Archived boards and tasks", |ui| {
            for board in book.boards.iter().filter(|b| b.archived) {
                if ui
                    .button(format!("Restore board: {}", board.name))
                    .clicked()
                {
                    commands.push(Command::ArchiveBoard {
                        id: board.id,
                        archived: false,
                    });
                }
            }
            for task in book.tasks.values().filter(|t| t.archived) {
                if ui.button(format!("Restore task: {}", task.title)).clicked() {
                    commands.push(Command::ArchiveTask {
                        id: task.id,
                        archived: false,
                    });
                }
            }
        });
        ui.horizontal(|ui| {
            let label = ui.label("Search tasks");
            ui.text_edit_singleline(&mut self.search)
                .labelled_by(label.id);
            if ui.small_button("Clear search").clicked() {
                self.search.clear();
            }
        });
        if !self.search.trim().is_empty() {
            for task in book.search(self.search.trim()) {
                ui.push_id(task.id, |ui| self.task_card(ui, snapshot, task, commands));
            }
            return;
        }
        if self
            .board
            .and_then(|id| book.board(id))
            .is_none_or(|b| b.archived)
        {
            self.board = book.boards.iter().rev().find(|b| !b.archived).map(|b| b.id);
        }
        ui.horizontal_wrapped(|ui| {
            for board in book.boards.iter().filter(|b| !b.archived) {
                ui.selectable_value(&mut self.board, Some(board.id), &board.name);
            }
        });
        let Some(board) = self.board.and_then(|id| book.board(id)) else {
            ui.add_space(30.0);
            ui.label("Create your first board to start planning.");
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
    fn timer(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot, commands: &mut Vec<Command>) {
        let timer = &snapshot.state.timer;
        ui.label(RichText::new("YOUR NEXT SMALL STEP").small().weak());
        ui.heading(match timer.mode() {
            Mode::Focus => "Make time for what matters.",
            _ => "A moment to recharge.",
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            for mode in [Mode::Focus, Mode::ShortBreak, Mode::LongBreak] {
                if ui
                    .add_enabled(
                        !matches!(timer.phase(), Phase::Running | Phase::Paused),
                        egui::Button::new(mode_name(mode)).selected(timer.mode() == mode),
                    )
                    .clicked()
                {
                    commands.push(Command::Mode(mode));
                }
            }
        });
        let task = timer
            .selected_target()
            .and_then(|target| target.task_id)
            .and_then(|id| snapshot.state.boards.task(id));
        ui.label(
            task.map(|t| t.title.as_str())
                .unwrap_or("Unassigned focus · choose a task from Boards"),
        );
        if task.is_some() && ui.small_button("Continue unassigned").clicked() {
            commands.push(Command::Unassign);
        }
        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(270.0, 240.0), egui::Sense::hover());
            let center = rect.center();
            let radius = 103.0;
            let progress = timer
                .session()
                .map(|s| {
                    s.duration_ms as f32 / (s.duration_ms + timer.remaining_ms()).max(1) as f32
                })
                .unwrap_or(0.0);
            ui.painter().circle_stroke(
                center,
                radius,
                (5.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
            );
            if progress > 0.0 {
                let points: Vec<_> = (0..=80)
                    .map(|step| {
                        let angle = -std::f32::consts::FRAC_PI_2
                            + progress * std::f32::consts::TAU * step as f32 / 80.0;
                        center + egui::vec2(angle.cos(), angle.sin()) * radius
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(points, (5.0, ACCENT)));
            }
            let seconds = timer.remaining_ms().div_ceil(1_000);
            ui.put(
                egui::Rect::from_center_size(center, egui::vec2(230.0, 72.0)),
                egui::Label::new(
                    RichText::new(format!("{:02}:{:02}", seconds / 60, seconds % 60))
                        .size(52.0)
                        .monospace(),
                ),
            );
            ui.put(
                egui::Rect::from_center_size(
                    center + egui::vec2(0.0, 46.0),
                    egui::vec2(180.0, 24.0),
                ),
                egui::Label::new(RichText::new(mode_name(timer.mode())).small().weak()),
            );
            ui.advance_cursor_after_rect(rect);
            ui.add_space(12.0);
            let label = match timer.phase() {
                Phase::Running => "Pause",
                Phase::Paused => "Resume",
                Phase::Completed => match timer.next_mode() {
                    Mode::Focus => "Start focus",
                    _ => "Start break",
                },
                Phase::Ready => {
                    if timer.mode() == Mode::Focus {
                        "Start focus"
                    } else {
                        "Start break"
                    }
                }
            };
            if ui
                .add_sized(
                    [180.0, 42.0],
                    egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(ACCENT),
                )
                .clicked()
            {
                commands.push(if timer.phase() == Phase::Running {
                    Command::Pause
                } else {
                    Command::Start
                });
            }
            if let Some(reason) = timer.pause_reason() {
                ui.label(RichText::new(format!("Paused · {reason:?}")).small().weak());
            }
            if matches!(timer.phase(), Phase::Running | Phase::Paused) {
                ui.horizontal(|ui| {
                    for minutes in [5, 10] { if ui.button(format!("+{minutes} min")).clicked() { commands.push(Command::Extend(minutes)); } }
                    if ui.button("Finish early").clicked() { commands.push(Command::Finish); }
                    if ui.button("Discard session").clicked() { self.confirmation = Some(("Discard this session and its unsaved focus time? Previously completed sessions will remain.".into(), Command::Discard)); }
                });
            }
            if timer.phase() == Phase::Completed {
                ui.label("Session saved. Your next phase is ready.");
            }
            ui.add_space(18.0);
            ui.label(
                RichText::new(format!(
                    "Completed focus sessions: {}",
                    timer.completed_focuses()
                ))
                .small()
                .weak(),
            );
        });
    }
}

pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Focus => "FOCUS",
        Mode::ShortBreak => "SHORT BREAK",
        Mode::LongBreak => "LONG BREAK",
    }
}

fn markdown(ui: &mut egui::Ui, text: &str) {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut job = egui::text::LayoutJob::default();
    let mut bold = false;
    let mut italic = false;
    for event in Parser::new(text) {
        match event {
            Event::Start(Tag::Strong | Tag::Heading { .. }) => bold = true,
            Event::End(TagEnd::Strong) => bold = false,
            Event::Start(Tag::Emphasis) => italic = true,
            Event::End(TagEnd::Emphasis) => italic = false,
            Event::Text(t) | Event::Code(t) => job.append(
                &t,
                0.0,
                egui::TextFormat {
                    font_id: egui::FontId::proportional(if bold { 17.0 } else { 14.0 }),
                    color: ui.visuals().text_color(),
                    italics: italic,
                    ..Default::default()
                },
            ),
            Event::SoftBreak
            | Event::HardBreak
            | Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::Heading(_)) => {
                bold = false;
                job.append("\n", 0.0, egui::TextFormat::default());
            }
            _ => {}
        }
    }
    ui.label(job);
}
