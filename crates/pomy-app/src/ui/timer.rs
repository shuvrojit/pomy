use super::*;

const BLUE: Color32 = Color32::from_rgb(65, 145, 247);

impl UiState {
    pub(super) fn timer(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        let timer = &snapshot.state.timer;
        let dark = ui.visuals().dark_mode;
        let text = if dark {
            Color32::from_rgb(237, 239, 243)
        } else {
            Color32::from_rgb(38, 42, 49)
        };
        let visuals = ui.visuals_mut();
        visuals.override_text_color = Some(text);
        visuals.selection.bg_fill = BLUE.gamma_multiply(0.25);
        visuals.selection.stroke = egui::Stroke::new(1.0, BLUE);
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
        ] {
            widget.corner_radius = 7.into();
        }
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new("Timer").size(28.0).strong());
        ui.weak(if timer.mode() == Mode::Focus {
            "Choose a task and make time for it."
        } else {
            "Take a break, or choose your next focus task."
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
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
        self.timer_task_picker(ui, snapshot, commands);
        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            let compact = ui.ctx().content_rect().height() < 650.0;
            let diameter = if compact { 164.0 } else { 224.0 };
            let (rect, _) = ui.allocate_exact_size(Vec2::new(diameter + 20.0, diameter), egui::Sense::hover());
            let center = rect.center();
            let radius = diameter / 2.0 - 12.0;
            let progress = timer
                .session()
                .map(|s| {
                    s.duration_ms as f32 / (s.duration_ms + timer.remaining_ms()).max(1) as f32
                })
                .unwrap_or(0.0);
            let progress = super::motion::value(ui.ctx(), ui.id().with("timer_progress"), progress);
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
                ui.painter().add(egui::Shape::line(points, (5.0, BLUE)));
            }
            let seconds = timer.remaining_ms().div_ceil(1_000);
            ui.put(
                egui::Rect::from_center_size(center, egui::vec2(230.0, 72.0)),
                egui::Label::new(
                    RichText::new(format!("{:02}:{:02}", seconds / 60, seconds % 60))
                        .size(if compact { 40.0 } else { 52.0 })
                        .monospace(),
                ),
            );
            ui.put(
                egui::Rect::from_center_size(
                    center + egui::vec2(0.0, if compact { 33.0 } else { 46.0 }),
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
                    Mode::Focus => "Focus now",
                    _ => "Start break",
                },
                Phase::Ready => {
                    if timer.mode() == Mode::Focus {
                        "Focus now"
                    } else {
                        "Start break"
                    }
                }
            };
            if ui
                .add_sized(
                    [180.0, 42.0],
                    egui::Button::new(RichText::new(label).color(Color32::WHITE)).fill(BLUE),
                )
                .clicked()
            {
                commands.push(if timer.phase() == Phase::Running {
                    Command::Pause
                } else if label == "Focus now" {
                    Command::StartFocus
                } else {
                    Command::Start
                });
            }
            let active = matches!(timer.phase(), Phase::Running | Phase::Paused);
            if label != "Focus now" && (!active || timer.mode() != Mode::Focus) {
                let focus_label = if active { "Finish break & focus" } else { "Focus now" };
                if ui.button(focus_label).clicked() {
                    commands.push(Command::StartFocus);
                }
            }
            if let Some(reason) = timer.pause_reason() {
                ui.label(RichText::new(format!("Paused · {reason:?}")).small().weak());
            }
            if matches!(timer.phase(), Phase::Running | Phase::Paused) {
                ui.horizontal_wrapped(|ui| {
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

    fn timer_task_picker(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        let timer = &snapshot.state.timer;
        let book = &snapshot.state.boards;
        let selected = timer.selected_target().and_then(|target| target.task_id);
        let selected_text = selected
            .and_then(|id| book.task(id))
            .map(|task| {
                format!(
                    "{} · {}",
                    task.title,
                    book.board(task.board_id)
                        .map(|b| b.name.as_str())
                        .unwrap_or("Board")
                )
            })
            .unwrap_or_else(|| "No task · focus without a task".into());
        egui::Frame::group(ui.style())
            .fill(if ui.visuals().dark_mode {
                Color32::from_rgb(32, 34, 38)
            } else {
                Color32::WHITE
            })
            .inner_margin(12)
            .corner_radius(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong(if timer.mode() == Mode::Focus {
                    "What are you focusing on?"
                } else {
                    "Next focus task"
                });
                let mut selected_task = false;
                let picker = egui::ComboBox::from_id_salt("timer_task")
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .selected_text(&selected_text)
                    .width(ui.available_width())
                    .truncate()
                    .height(260.0)
                    .show_ui(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        let search = ui.add(
                            egui::TextEdit::singleline(&mut self.timer_task_search)
                                .hint_text("Search tasks or boards")
                                .desired_width(ui.available_width()),
                        );
                        if !self.timer_picker_open {
                            search.request_focus();
                        }
                        search.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::TextEdit,
                                true,
                                "Search tasks",
                            )
                        });
                        if ui.selectable_label(selected.is_none(), "No task").clicked() {
                            selected_task = true;
                            commands.push(Command::Unassign);
                            self.timer_task_search.clear();
                            ui.close();
                        }
                        let query = self.timer_task_search.trim().to_lowercase();
                        let mut count = 0;
                        for board in book.boards.iter().filter(|b| !b.archived) {
                            for column in board
                                .columns
                                .iter()
                                .filter(|c| c.role != pomy_core::ColumnRole::Done)
                            {
                                for task in book.tasks_in(column.id) {
                                    let label = format!("{} · {}", task.title, board.name);
                                    if !label.to_lowercase().contains(&query) {
                                        continue;
                                    }
                                    count += 1;
                                    if ui
                                        .selectable_label(selected == Some(task.id), &label)
                                        .clicked()
                                    {
                                        selected_task = true;
                                        commands.push(Command::FocusTask(task.id));
                                        self.timer_task_search.clear();
                                        ui.close();
                                    }
                                }
                            }
                        }
                        if count == 0 {
                            ui.weak(if query.is_empty() {
                                "No active tasks. Create one in Boards."
                            } else {
                                "No tasks match your search."
                            });
                        }
                        ui.separator();
                        if ui.button("Open Boards").clicked() {
                            self.page = Page::Boards;
                            self.timer_task_search.clear();
                            ui.close();
                        }
                    });
                self.timer_picker_open = picker.inner.is_some();
                if selected_task {
                    picker.response.request_focus();
                }
                picker.response.widget_info(|| {
                    let mut info =
                        egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Focus task");
                    info.current_text_value = Some(selected_text.clone());
                    info
                });
            });
    }
}
