mod usage;

use super::{Command, Snapshot, history};
use chrono::{Local, TimeZone};
use eframe::egui;
use pomy_core::Activity;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct ActivityView {
    filters: history::HistoryView,
}

impl ActivityView {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        snapshot: &Snapshot,
        commands: &mut Vec<Command>,
    ) -> bool {
        let colors = history::charts::Colors::new(ui.visuals().dark_mode);
        colors.apply(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.spacing_mut().interact_size.y = 32.0;
        let open_settings = ui
            .horizontal(|ui| {
                ui.label(egui::RichText::new("Activity").size(28.0).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.button("Tracking settings").clicked()
                })
                .inner
            })
            .inner;
        ui.label(
            egui::RichText::new("See how your application time is distributed.")
                .color(colors.muted),
        );
        ui.label(
            egui::RichText::new(if snapshot.state.preferences.capture_activity {
                "Activity tracking is on"
            } else {
                "Activity tracking is off"
            })
            .size(12.0)
            .color(colors.muted),
        );
        ui.add_space(10.0);

        let apps = usage_apps(snapshot);
        let query = self.filters.filters(ui, snapshot, &apps);
        ui.horizontal_wrapped(|ui| {
            ui.small("Dates use this computer's local time zone.");
        });
        ui.add_space(12.0);
        usage::show(ui, snapshot, &query, colors, commands);
        open_settings
    }
}

fn usage_apps(snapshot: &Snapshot) -> BTreeSet<String> {
    snapshot
        .usage
        .iter()
        .chain(snapshot.current_usage.iter())
        .filter_map(|interval| match &interval.activity {
            Activity::App { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn local_time(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "Unknown time".into())
}
