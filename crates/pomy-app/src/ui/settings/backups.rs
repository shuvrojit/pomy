use super::controls::{Colors, toggle};
use crate::Snapshot;
use eframe::egui::{self, RichText};
use pomy_core::Preferences;

pub(super) fn show(
    ui: &mut egui::Ui,
    preferences: &mut Preferences,
    unit: &mut Option<u32>,
    snapshot: &Snapshot,
    colors: Colors,
) {
    let settings = &mut preferences.auto_backup;
    toggle(
        ui,
        &mut settings.enabled,
        "Automatic backups",
        "Save a separate JSON backup at your chosen interval.",
        colors,
    );
    ui.add_enabled_ui(settings.enabled, |ui| {
        let label = ui.label("Backup folder");
        ui.add(
            egui::TextEdit::singleline(&mut settings.directory)
                .desired_width(f32::INFINITY)
                .hint_text("Choose a folder or enter its full path"),
        )
        .labelled_by(label.id);
        if ui.button("Browse backup folder").clicked() {
            let mut dialog = rfd::FileDialog::new().set_title("Choose automatic backup folder");
            if !settings.directory.is_empty() {
                dialog = dialog.set_directory(&settings.directory);
            }
            if let Some(folder) = dialog.pick_folder() {
                settings.directory = folder.to_string_lossy().into_owned();
            }
        }
        let unit = unit.get_or_insert_with(|| {
            if settings.interval_minutes.is_multiple_of(1440) {
                1440
            } else if settings.interval_minutes.is_multiple_of(60) {
                60
            } else {
                1
            }
        });
        let mut count = (settings.interval_minutes / *unit).max(1);
        ui.horizontal_wrapped(|ui| {
            let label = ui.label("Back up every");
            let edited = ui
                .add(egui::DragValue::new(&mut count).range(1..=525_600 / *unit))
                .labelled_by(label.id)
                .changed();
            let before = *unit;
            let response = egui::ComboBox::from_id_salt("auto_backup_unit")
                .width(90.0)
                .selected_text(unit_name(*unit))
                .show_ui(ui, |ui| {
                    for (value, label) in [(1, "Minutes"), (60, "Hours"), (1440, "Days")] {
                        ui.selectable_value(unit, value, label);
                    }
                })
                .response;
            response.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::ComboBox,
                    ui.is_enabled(),
                    "Backup interval unit",
                )
            });
            if edited || before != *unit {
                settings.interval_minutes = count.clamp(1, 525_600 / *unit) * *unit;
            }
        });
    });
    if let Err(error) = settings.validate() {
        ui.colored_label(colors.danger, error);
    }
    ui.label(RichText::new("The first backup runs after enabling. Keep Pomy running, including in the background; missed backups run when you reopen it.").size(11.0).color(colors.muted));
    ui.label(
        RichText::new("Each backup includes your daily logs. Earlier backup files are kept.")
            .size(11.0)
            .color(colors.muted),
    );
    if *settings != snapshot.state.preferences.auto_backup {
        ui.label(RichText::new("Save changes to apply this backup schedule.").color(colors.muted));
    }
    if snapshot.state.preferences.auto_backup.enabled {
        let status = &snapshot.auto_backup;
        if status.in_progress {
            ui.label("Creating automatic backup…");
        }
        if let Some(error) = &status.error {
            ui.colored_label(colors.danger, format!("Automatic backup failed: {error}"));
            ui.small(
                "Pomy will retry automatically. Check that the folder is available and writable.",
            );
        }
        if let Some(last) = status.last_success {
            ui.label(format!(
                "Last backup: {}",
                last.with_timezone(&chrono::Local)
                    .format("%b %-d, %Y at %H:%M")
            ));
        } else {
            ui.label("No automatic backup yet");
        }
        if let Some(next) = status.next_due {
            ui.label(format!(
                "Next backup: {}",
                next.with_timezone(&chrono::Local)
                    .format("%b %-d, %Y at %H:%M")
            ));
        }
    }
}

fn unit_name(minutes: u32) -> &'static str {
    match minutes {
        1440 => "Days",
        60 => "Hours",
        _ => "Minutes",
    }
}
