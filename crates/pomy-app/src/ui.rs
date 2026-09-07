use crate::{Command, Snapshot};
use eframe::egui::{self, Color32, RichText, Vec2};
use pomy_core::{Mode, Phase, Theme};
mod boards;
mod history;
mod navigation;
mod settings;
mod timer;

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
    quit_requested: bool,
    navigation_collapsed: bool,
    timer_task_search: String,
    timer_picker_open: bool,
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
    /// Consume an explicit exit request for the desktop host to pause and save.
    pub fn take_quit_request(&mut self) -> bool {
        std::mem::take(&mut self.quit_requested)
    }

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
