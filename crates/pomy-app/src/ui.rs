use crate::{Command, Snapshot};
use eframe::egui::{self, Color32, RichText, Vec2};
use pomy_core::{Mode, Phase, Theme};

const ACCENT: Color32 = Color32::from_rgb(205, 89, 61);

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
}

impl UiState {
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
                egui::ScrollArea::vertical().show(ui, |ui| match self.page {
                    Page::Timer => self.timer(ui, snapshot, &mut commands),
                    Page::Boards => {
                        ui.heading("Boards");
                    }
                    Page::History => {
                        ui.heading("History");
                    }
                    Page::Settings => {
                        ui.heading("Settings");
                    }
                });
            });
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
        let task = timer
            .selected_target()
            .and_then(|target| target.task_id)
            .and_then(|id| snapshot.state.boards.task(id));
        ui.label(
            task.map(|t| t.title.as_str())
                .unwrap_or("Unassigned focus · choose a task from Boards"),
        );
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
            if matches!(timer.phase(), Phase::Running | Phase::Paused)
                && ui.button("Finish early").clicked()
            {
                commands.push(Command::Finish);
            }
            if timer.phase() == Phase::Completed {
                ui.label("Session saved. Your next phase is ready.");
            }
            ui.add_space(18.0);
            ui.label(
                RichText::new(format!(
                    "{} completed focus sessions in this cycle history",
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
