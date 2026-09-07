use crate::{Command, Snapshot};
use eframe::egui::{self, Color32, RichText, Vec2};
use pomy_core::{Mode, Phase, Theme};
mod boards;
mod history;
mod navigation;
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
    navigation_collapsed: bool,
    focus_board_name: bool,
    board_composer_open: bool,
    board_name: String,
    task_title: String,
    task_composer: Option<uuid::Uuid>,
    focus_task_title: bool,
    board: Option<uuid::Uuid>,
    editor: Option<pomy_core::Task>,
    preferences: Option<pomy_core::Preferences>,
    excluded_apps_text: Option<String>,
    saved_preferences: Option<pomy_core::Preferences>,
    schedule: Option<pomy_core::TimerSettings>,
    saved_schedule: Option<pomy_core::TimerSettings>,
    desktop_details_open: bool,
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
        self.navigation(ui, background, snapshot, &mut commands);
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
                if self.page == Page::Settings {
                    self.settings(ui, snapshot, &mut commands);
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                        Page::Timer => self.timer(ui, snapshot, &mut commands),
                        Page::Boards => self.boards(ui, snapshot, &mut commands),
                        Page::History => self.history.show(ui, snapshot, &mut commands),
                        Page::Settings => unreachable!(),
                    });
                }
            });
        self.board_composer(ui, &mut commands);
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
            let mut confirmed = false;
            egui::Modal::new(egui::Id::new("confirm_action")).show(ui.ctx(), |ui| {
                ui.set_max_width(420.0);
                ui.heading("Confirm this action");
                ui.label(message);
                ui.horizontal(|ui| {
                    if ui.button("Confirm deletion").clicked() {
                        commands.push(action.clone());
                        confirmed = true;
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
            if close {
                self.confirmation = None;
                if confirmed {
                    self.preferences = None;
                    self.schedule = None;
                }
            }
        }
        commands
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
