use super::*;
use pomy_core::{DistractionRule, Preferences};

impl UiState {
    pub(super) fn settings(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        if self.saved_preferences.as_ref() != Some(&snapshot.state.preferences) {
            let saved = &snapshot.state.preferences;
            let only_theme_changed = self.saved_preferences.as_ref().is_some_and(|previous| {
                let mut previous = previous.clone();
                previous.theme = saved.theme;
                previous == *saved
            });
            if only_theme_changed && let Some(draft) = &mut self.preferences {
                draft.theme = saved.theme;
            } else {
                self.preferences = Some(saved.clone());
            }
            self.saved_preferences = Some(saved.clone());
        }
        if self.saved_schedule.as_ref() != Some(snapshot.state.timer.settings()) {
            self.schedule = Some(snapshot.state.timer.settings().clone());
            self.saved_schedule = self.schedule.clone();
        }
        ui.heading("Make Pomy yours.");
        ui.label("Your records stay on this device. You decide what is collected.");
        let prefs = self
            .preferences
            .get_or_insert_with(|| snapshot.state.preferences.clone());
        ui.checkbox(
            &mut prefs.capture_activity,
            "Record foreground applications during focus",
        );
        ui.add_enabled_ui(prefs.capture_activity, |ui| {
            ui.checkbox(&mut prefs.capture_titles, "Also record window titles");
        });
        ui.small("Titles can contain document names, URLs, and other private text. Changing consent affects future observations; use data controls to remove history.");
        ui.horizontal(|ui| {
            if ui.button("Save preferences").clicked() {
                commands.push(Command::Preferences(prefs.clone()));
            }
            if ui.button("Revert edits").clicked() {
                *prefs = snapshot.state.preferences.clone();
            }
        });
        ui.separator();
        ui.collapsing("Data and backups", |ui| {
            if ui.button("Export JSON backup").clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("Pomy backup", &["json"]).set_file_name("pomy-backup.json").save_file() {
                commands.push(Command::ExportBackup(path));
            }
            let stopped = !matches!(snapshot.state.timer.phase(), Phase::Running | Phase::Paused);
            ui.add_enabled_ui(stopped, |ui| {
                if ui.button("Restore JSON backup").clicked()
                    && let Some(path) = rfd::FileDialog::new().add_filter("Pomy backup", &["json"]).pick_file() {
                    commands.push(Command::RestoreBackup(path));
                }
                ui.small("Restore validates the file and saves a backup of your current data before replacing it.");
                ui.horizontal(|ui| {
                    if ui.button("Delete history").clicked() { self.confirmation = Some(("Delete all recorded sessions? Boards and preferences will remain. Exported backup files are separate.".into(), Command::DeleteHistory)); }
                    if ui.button("Delete all data").clicked() { self.confirmation = Some(("Delete all sessions, boards, tasks, and preferences? This cannot be undone here. Exported backup files are separate.".into(), Command::DeleteAll)); }
                });
            });
            if !stopped { ui.label("Finish or discard the current session before restoring or deleting data."); }
        });
        ui.collapsing("Privacy and distraction rules", |ui| {
            privacy(ui, prefs, snapshot)
        });
        ui.collapsing("Appearance and desktop controls", |ui| {
            egui::ComboBox::from_label("Appearance").selected_text(format!("{:?}", prefs.theme)).show_ui(ui, |ui| {
                for theme in [Theme::System, Theme::Light, Theme::Dark] { ui.selectable_value(&mut prefs.theme, theme, format!("{theme:?}")); }
            });
            ui.checkbox(&mut prefs.notifications, "Show session notifications");
            ui.checkbox(&mut prefs.sound, "Play a completion sound");
            ui.checkbox(&mut prefs.close_to_tray, "Keep running in the tray when closing the window");
            ui.checkbox(&mut prefs.launch_at_login, "Launch at login");
            let mut shortcut = prefs.global_shortcut.is_some();
            if ui.checkbox(&mut shortcut, "Enable a global start / pause shortcut").changed() {
                prefs.global_shortcut = shortcut.then(|| "Ctrl+Shift+Space".into());
            }
            if let Some(shortcut) = &mut prefs.global_shortcut {
                let label = ui.label("Shortcut");
                ui.text_edit_singleline(shortcut).labelled_by(label.id);
                ui.small("Example: Ctrl+Shift+Space. Wayland desktops approve bindings in their shortcut portal.");
            }
        });
        ui.collapsing("Timer schedule", |ui| {
            let settings = self
                .schedule
                .get_or_insert_with(|| snapshot.state.timer.settings().clone());
            ui.add_enabled_ui(
                !matches!(snapshot.state.timer.phase(), Phase::Running | Phase::Paused),
                |ui| {
                    for (label, value, max) in [
                        ("Focus minutes", &mut settings.focus_minutes, 180),
                        ("Short break minutes", &mut settings.short_break_minutes, 60),
                        ("Long break minutes", &mut settings.long_break_minutes, 60),
                        (
                            "Focus sessions before a long break",
                            &mut settings.long_break_every,
                            12,
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(label);
                            ui.add(egui::DragValue::new(value).range(1..=max));
                        });
                    }
                    ui.checkbox(
                        &mut settings.auto_start,
                        "Start the next phase automatically",
                    );
                    if ui.button("Save schedule").clicked() {
                        commands.push(Command::ConfigureTimer(settings.clone()));
                    }
                },
            );
            ui.small("Finish or discard the current session before changing its schedule.");
        });
        ui.collapsing("Desktop capabilities", |ui| {
            let caps = &snapshot.capabilities;
            egui::Grid::new("capabilities")
                .striped(true)
                .show(ui, |ui| {
                    for (name, value) in [
                        ("Foreground application", &caps.foreground),
                        ("Window title", &caps.titles),
                        ("Idle detection", &caps.idle),
                        ("Screen lock", &caps.lock),
                        ("Sleep / suspend", &caps.sleep),
                    ] {
                        ui.label(name);
                        ui.label(value.to_string());
                        ui.end_row();
                    }
                    for (name, value) in &self.desktop_status {
                        ui.label(name);
                        ui.label(value);
                        ui.end_row();
                    }
                });
            #[cfg(target_os = "macos")]
            if ui
                .button("Request title accessibility permission")
                .clicked()
            {
                pomy_platform::request_accessibility_permission();
            }
        });
    }
}

fn privacy(ui: &mut egui::Ui, prefs: &mut Preferences, snapshot: &Snapshot) {
    ui.horizontal(|ui| {
        ui.label("Idle after minutes");
        ui.add(egui::DragValue::new(&mut prefs.idle_minutes).range(1..=60));
    });
    ui.label("Excluded applications (exact names, one per line)");
    let mut excluded = prefs.excluded_apps.join("\n");
    if ui
        .add(egui::TextEdit::multiline(&mut excluded).desired_rows(3))
        .changed()
    {
        prefs.excluded_apps = excluded
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
    }
    ui.separator();
    ui.label("Distraction rules use case-insensitive regular expressions. App and title must both match when both are entered.");
    let mut remove = None;
    for (i, rule) in prefs.distraction_rules.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::ComboBox::from_label("Applies to")
                    .selected_text(
                        rule.board_id
                            .and_then(|id| snapshot.state.boards.board(id))
                            .map(|b| b.name.as_str())
                            .unwrap_or("All boards"),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut rule.board_id, None, "All boards");
                        for board in &snapshot.state.boards.boards {
                            ui.selectable_value(&mut rule.board_id, Some(board.id), &board.name);
                        }
                    });
                let label = ui.label("Application pattern");
                ui.text_edit_singleline(&mut rule.app_pattern)
                    .labelled_by(label.id);
                let label = ui.label("Title pattern");
                ui.text_edit_singleline(&mut rule.title_pattern)
                    .labelled_by(label.id);
                if let Err(error) = rule.validate() {
                    ui.colored_label(ACCENT, error);
                }
                if ui.button("Remove rule").clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        prefs.distraction_rules.remove(i);
    }
    if ui.button("Add distraction rule").clicked() {
        prefs.distraction_rules.push(DistractionRule {
            board_id: None,
            app_pattern: String::new(),
            title_pattern: String::new(),
        });
    }
}
