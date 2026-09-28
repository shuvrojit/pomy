use crate::{Command, Snapshot};
use eframe::egui::{self, Color32, RichText, Vec2};
use pomy_core::{Mode, Phase, Theme};
mod boards;
mod clipboard;
use clipboard::copy_button;
mod activity;
mod history;
mod logger;
mod manual_time;
mod motion;
mod navigation;
mod notes;
mod settings;
mod task_editor;
mod timer;

const ACCENT: Color32 = Color32::from_rgb(190, 76, 49);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Timer,
    Boards,
    History,
    Activity,
    Logger,
    Notes,
    Settings,
}

#[derive(Default)]
pub struct UiState {
    pub page: Page,
    pub desktop_status: Vec<(String, String)>,
    quit_requested: bool,
    navigation_collapsed: bool,
    motion: motion::Motion,
    timer_task_search: String,
    timer_picker_open: bool,
    focus_board_name: bool,
    board_composer_open: bool,
    board_name: String,
    board_name_invalid: bool,
    board_creation_pending: Option<std::collections::BTreeSet<uuid::Uuid>>,
    board_creation_retry_needed: bool,
    task_title: String,
    task_composer: Option<uuid::Uuid>,
    focus_task_title: bool,
    board: Option<uuid::Uuid>,
    editor: Option<task_editor::TaskEditor>,
    manual_time: Option<manual_time::ManualTimeEditor>,
    preferences: Option<pomy_core::Preferences>,
    excluded_apps_text: Option<String>,
    backup_interval_unit: Option<u32>,
    saved_preferences: Option<pomy_core::Preferences>,
    schedule: Option<pomy_core::TimerSettings>,
    saved_schedule: Option<pomy_core::TimerSettings>,
    desktop_details_open: bool,
    reveal_activity_settings: bool,
    history: history::HistoryView,
    activity: activity::ActivityView,
    logger: logger::LogView,
    notes: notes::NotesView,
    confirmation: Option<(String, Command)>,
    search: String,
    board_name_editor: Option<boards::NameEditor>,
}

impl UiState {
    /// Open or refocus the current quick note without replacing other page drafts.
    pub fn open_quick_note(&mut self) {
        self.notes.open_quick_note();
    }

    /// Continue saving journal and quick-note drafts when the window is hidden. Before quitting,
    /// the host drains these commands using acknowledged runtime requests.
    pub fn save_pending_logs(&mut self, snapshot: &Snapshot) -> Vec<Command> {
        let mut commands = Vec::new();
        self.logger.flush(snapshot, &mut commands);
        self.notes.flush(snapshot, &mut commands);
        commands
    }

    /// Consume an explicit exit request for the desktop host to pause and save.
    pub fn take_quit_request(&mut self) -> bool {
        std::mem::take(&mut self.quit_requested)
    }

    pub fn open_settings(&mut self) {
        self.page = Page::Settings;
        self.preferences = None;
        self.schedule = None;
        self.reveal_activity_settings = false;
    }
    pub fn show(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot) -> Vec<Command> {
        let mut commands = Vec::new();
        self.logger.flush(snapshot, &mut commands);
        self.notes.flush(snapshot, &mut commands);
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
        let reduced = if self.page == Page::Settings {
            self.preferences
                .as_ref()
                .unwrap_or(&snapshot.state.preferences)
                .reduce_motion
        } else {
            snapshot.state.preferences.reduce_motion
        };
        self.motion.configure(ui.ctx(), reduced);
        let background = if ui.visuals().dark_mode {
            Color32::from_rgb(27, 29, 30)
        } else {
            Color32::from_rgb(247, 246, 242)
        };
        self.navigation(ui, background, snapshot, &mut commands);
        let page_progress = self.motion.page_progress(ui.ctx(), self.page);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(background).inner_margin(24))
            .show(ui, |ui| {
                // Paint only: keep layout, editing, commands, and autosave live.
                ui.multiply_opacity(0.35 + 0.65 * page_progress);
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
                } else if self.page == Page::Logger {
                    if let Some(id) = self.logger.show(ui, snapshot)
                        && let Some(task) = snapshot.state.boards.task(id)
                    {
                        self.editor = Some(task_editor::TaskEditor::new(task));
                    }
                } else {
                    ui.push_id(self.page, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                            Page::Timer => self.timer(ui, snapshot, &mut commands),
                            Page::Boards => self.boards(ui, snapshot, &mut commands),
                            Page::History => self.history.show(ui, snapshot, &mut commands),
                            Page::Activity => {
                                if self.activity.show(ui, snapshot, &mut commands) {
                                    self.open_settings();
                                    self.reveal_activity_settings = true;
                                }
                            }
                            Page::Notes => {
                                if let Some(id) = self.notes.show_list(ui, snapshot) {
                                    self.confirmation = Some((
                                        "Delete this quick note? This cannot be undone.".into(),
                                        Command::DeleteQuickNote(id),
                                    ));
                                }
                            }
                            Page::Logger => unreachable!(),
                            Page::Settings => unreachable!(),
                        })
                    });
                }
            });
        self.logger.flush(snapshot, &mut commands);
        // Keep other modal drafts intact while the tray's quick composer owns
        // keyboard input, including shortcuts handled outside egui widgets.
        if !self.notes.is_open() {
            self.board_composer(ui, snapshot, &mut commands);
            if let Some(editor) = &mut self.board_name_editor
                && editor.show(ui.ctx(), snapshot, &mut commands)
            {
                self.board_name_editor = None;
            }
            if let Some(editor) = &mut self.editor
                && editor.show(ui.ctx(), snapshot, &mut commands)
            {
                self.editor = None;
            }
            if let Some(editor) = &mut self.manual_time
                && editor.show(ui.ctx(), snapshot, &mut commands)
            {
                self.manual_time = None;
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
        }
        self.notes.show_editor(ui.ctx(), snapshot, &mut commands);
        self.notes.flush(snapshot, &mut commands);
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
