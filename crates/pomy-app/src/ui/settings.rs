mod backups;
mod controls;

use super::*;
use controls::{BLUE, Colors, number, section, toggle};
use pomy_core::{DistractionRule, Preferences};

impl UiState {
    pub(super) fn settings(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) {
        if self.preferences.is_none() {
            self.excluded_apps_text = None;
            self.backup_interval_unit = None;
        }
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
                self.excluded_apps_text = None;
                self.backup_interval_unit = None;
            }
            self.saved_preferences = Some(saved.clone());
        }
        if self.saved_schedule.as_ref() != Some(snapshot.state.timer.settings()) {
            self.schedule = Some(snapshot.state.timer.settings().clone());
            self.saved_schedule = self.schedule.clone();
        }

        let colors = Colors::new(ui.visuals().dark_mode);
        let reveal_activity = std::mem::take(&mut self.reveal_activity_settings);
        colors.apply(ui);
        let width = ui.available_width();
        let prefs = self
            .preferences
            .get_or_insert_with(|| snapshot.state.preferences.clone());
        let schedule = self
            .schedule
            .get_or_insert_with(|| snapshot.state.timer.settings().clone());
        let excluded = self
            .excluded_apps_text
            .get_or_insert_with(|| prefs.excluded_apps.join("\n"));
        let stopped = !matches!(snapshot.state.timer.phase(), Phase::Running | Phase::Paused);
        let height = (ui.available_height() - 82.0).max(120.0);
        egui::ScrollArea::vertical().id_salt("settings_content")
            .max_width(width).max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Settings").size(28.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Quit Pomy").on_hover_text("Pause, save, and exit Pomy").clicked() {
                            self.quit_requested = true;
                        }
                    });
                });
                ui.add_space(14.0);
                section(ui, "General", colors, |ui| {
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 170.0).max(80.0);
                        let label = ui.allocate_ui_with_layout(egui::vec2(width, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.set_min_size(egui::vec2(width, 30.0));
                            ui.label("Appearance")
                        }).inner;
                        egui::ComboBox::from_id_salt("settings_appearance").width(160.0)
                            .selected_text(format!("{:?}", prefs.theme))
                            .show_ui(ui, |ui| {
                                for (theme, label) in [(Theme::System, "System"), (Theme::Light, "Light"), (Theme::Dark, "Dark")] {
                                    ui.selectable_value(&mut prefs.theme, theme, label);
                                }
                            }).response.labelled_by(label.id);
                    });
                    ui.add_space(6.0);
                    toggle(
                        ui,
                        &mut prefs.reduce_motion,
                        "Reduce motion",
                        "Show changes instantly instead of animating.",
                        colors,
                    );
                    toggle(ui, &mut prefs.notifications, "Show session notifications", "", colors);
                    toggle(ui, &mut prefs.sound, "Play a completion sound", "", colors);
                    toggle(ui, &mut prefs.close_to_tray, "Keep running when closing the window", "Reopen Pomy from its launcher or tray. Use Quit Pomy to exit.", colors);
                    toggle(ui, &mut prefs.launch_at_login, "Launch at login", "", colors);
                    let mut shortcut = prefs.global_shortcut.is_some();
                    toggle(ui, &mut shortcut, "Enable a global start / pause shortcut", "", colors);
                    if shortcut != prefs.global_shortcut.is_some() {
                        prefs.global_shortcut = shortcut.then(|| "Ctrl+Shift+Space".into());
                    }
                    if let Some(shortcut) = &mut prefs.global_shortcut {
                        let label = ui.label("Shortcut");
                        ui.add(egui::TextEdit::singleline(shortcut).desired_width(f32::INFINITY)).labelled_by(label.id);
                        ui.small("Example: Ctrl+Shift+Space. Wayland asks you to approve the binding.");
                    }
                    if ui.button("Desktop status").clicked() { self.desktop_details_open = true; }
                });
                section(ui, "Timer", colors, |ui| {
                    ui.add_enabled_ui(stopped, |ui| {
                        number(ui, "Focus minutes", &mut schedule.focus_minutes, 180, " min");
                        number(ui, "Short break minutes", &mut schedule.short_break_minutes, 60, " min");
                        number(ui, "Long break minutes", &mut schedule.long_break_minutes, 60, " min");
                        number(ui, "Focus sessions before a long break", &mut schedule.long_break_every, 12, "");
                        toggle(ui, &mut schedule.auto_start, "Start the next phase automatically", "", colors);
                    });
                    if !stopped { ui.label(RichText::new("Finish or discard the current session to change the timer.").color(colors.muted)); }
                });
                let activity_section = section(ui, "Activity", colors, |ui| {
                    toggle(ui, &mut prefs.capture_activity, "Enable activity tracking", "Record foreground apps while Pomy is running, including outside focus sessions.", colors);
                    ui.add_enabled_ui(prefs.capture_activity, |ui| {
                        toggle(ui, &mut prefs.capture_titles, "Also record window titles", "Titles may include document names, URLs, or other private text.", colors);
                    });
                    ui.small("Turn off and save to stop recording apps and window titles. Your existing history stays available.");
                    ui.add_space(8.0);
                    number(ui, "Idle after minutes", &mut prefs.idle_minutes, 60, " min");
                    let label = ui.label("Excluded applications");
                    ui.small("Exact application names, one per line. These apps are never recorded.");
                    if ui.add(egui::TextEdit::multiline(excluded).desired_width(f32::INFINITY).desired_rows(2))
                        .labelled_by(label.id).changed() {
                        prefs.excluded_apps = excluded.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
                    }
                });
                if reveal_activity {
                    activity_section.scroll_to_me(Some(egui::Align::Min));
                }
                section(ui, "Distraction rules", colors, |ui| rules(ui, prefs, snapshot, colors));
                section(ui, "Data and backups", colors, |ui| {
                    backups::show(ui, prefs, &mut self.backup_interval_unit, snapshot, colors);
                    ui.separator();
                    data(ui, snapshot, commands, &mut self.confirmation, colors);
                });
            });
        let preferences_changed = *prefs != snapshot.state.preferences;
        let schedule_changed = *schedule != *snapshot.state.timer.settings();
        let dirty = preferences_changed || schedule_changed;
        let error = prefs.validate().and_then(|_| schedule.validate()).err();
        ui.add_space(8.0);
        ui.separator();
        if let Some(error) = &error {
            ui.label(
                RichText::new("Fix invalid settings before saving.")
                    .size(12.0)
                    .color(colors.danger),
            )
            .on_hover_text(error);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(if snapshot.error.is_some() {
                    "Changes not saved"
                } else if dirty {
                    "Unsaved changes"
                } else {
                    "All changes saved"
                })
                .size(12.0)
                .color(if snapshot.error.is_some() {
                    colors.danger
                } else {
                    colors.muted
                }),
            );
            if ui
                .add_enabled(dirty, egui::Button::new("Discard changes"))
                .clicked()
            {
                *prefs = snapshot.state.preferences.clone();
                *schedule = snapshot.state.timer.settings().clone();
                *excluded = prefs.excluded_apps.join("\n");
                self.backup_interval_unit = None;
            }
            if ui
                .add_enabled(
                    dirty
                        && error.is_none()
                        && snapshot.error.is_none()
                        && (!schedule_changed || stopped),
                    egui::Button::new(RichText::new("Save changes").color(Color32::WHITE))
                        .fill(BLUE),
                )
                .clicked()
            {
                commands.push(Command::SaveSettings {
                    preferences: prefs.clone(),
                    schedule: schedule_changed.then(|| schedule.clone()),
                });
            }
        });
        self.desktop_details(ui, snapshot);
    }

    fn desktop_details(&mut self, ui: &mut egui::Ui, snapshot: &Snapshot) {
        egui::Window::new("Desktop status")
            .open(&mut self.desktop_details_open)
            .collapsible(false)
            .resizable(true)
            .default_width(430.0)
            .show(ui.ctx(), |ui| {
                ui.label("Features available on this desktop");
                for (name, value) in [
                    ("Foreground application", &snapshot.capabilities.foreground),
                    ("Window title", &snapshot.capabilities.titles),
                    ("Idle detection", &snapshot.capabilities.idle),
                    ("Screen lock", &snapshot.capabilities.lock),
                    ("Sleep / suspend", &snapshot.capabilities.sleep),
                ] {
                    ui.strong(name);
                    ui.label(value.to_string());
                }
                for (name, value) in &self.desktop_status {
                    ui.strong(name);
                    ui.label(value);
                }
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

fn data(
    ui: &mut egui::Ui,
    snapshot: &Snapshot,
    commands: &mut Vec<Command>,
    confirmation: &mut Option<(String, Command)>,
    colors: Colors,
) {
    ui.small("Export your sessions, projects, daily logs, and preferences to a JSON file.");
    let stopped = !matches!(snapshot.state.timer.phase(), Phase::Running | Phase::Paused);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Export JSON backup").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Pomy backup", &["json"])
                .set_file_name("pomy-backup.json")
                .save_file()
        {
            commands.push(Command::ExportBackup(path));
        }
        if ui
            .add_enabled(stopped, egui::Button::new("Restore JSON backup"))
            .clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Pomy backup", &["json"])
                .pick_file()
        {
            commands.push(Command::RestoreBackup(path));
        }
    });
    ui.small("Restoring saves a backup of your current data before replacing it.");
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(stopped, egui::Button::new(RichText::new("Delete history").color(colors.danger))).clicked() {
            *confirmation = Some(("Delete all recorded session and application usage history? Boards, daily logs, quick notes, and preferences will remain. Exported backup files are separate.".into(), Command::DeleteHistory));
        }
        if ui.add_enabled(stopped, egui::Button::new(RichText::new("Delete all data").color(colors.danger))).clicked() {
            *confirmation = Some(("Delete all sessions, application usage, boards, tasks, daily logs, quick notes, and preferences? This cannot be undone here. Exported backup files are separate.".into(), Command::DeleteAll));
        }
    });
    if !stopped {
        ui.label("Finish or discard the current session before restoring or deleting data.");
    }
}

fn rules(ui: &mut egui::Ui, prefs: &mut Preferences, snapshot: &Snapshot, colors: Colors) {
    ui.small("Mark matching applications or titles as distracting in Analytics.");
    if !prefs.distraction_rules.is_empty() {
        ui.small("Patterns are case-insensitive regular expressions. If both patterns are set, both must match.");
    }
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
                    ui.colored_label(colors.danger, error);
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
