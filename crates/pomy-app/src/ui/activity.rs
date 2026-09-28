mod inputs;
mod organization;
mod usage;

use super::{Command, Snapshot, history};
use chrono::{Local, TimeZone};
use eframe::egui;
use pomy_core::{Activity, ActivityLabelFilter, UsageAssignment, UsageQuery};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct ActivityView {
    filters: history::HistoryView,
    editor: Option<organization::ApplicationLabelsEditor>,
    search: String,
    class: ActivityLabelFilter,
    tag: ActivityLabelFilter,
    assignment: UsageAssignment,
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
        let history = self.filters.filters_for_activity(ui, snapshot, &apps);
        let (classes, tags) = label_options(snapshot);
        ui.horizontal_wrapped(|ui| {
            label_filter(
                ui,
                "Class filter",
                "activity_class",
                &mut self.class,
                "All classes",
                "Unclassified",
                &classes,
            );
            label_filter(
                ui,
                "Tag filter",
                "activity_tag",
                &mut self.tag,
                "All tags",
                "Untagged",
                &tags,
            );
            egui::ComboBox::from_id_salt("activity_assignment")
                .selected_text(match self.assignment {
                    UsageAssignment::All => "All assignments",
                    UsageAssignment::Assigned => "Assigned",
                    UsageAssignment::Unassigned => "Unassigned",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.assignment,
                        UsageAssignment::All,
                        "All assignments",
                    );
                    ui.selectable_value(
                        &mut self.assignment,
                        UsageAssignment::Assigned,
                        "Assigned",
                    );
                    ui.selectable_value(
                        &mut self.assignment,
                        UsageAssignment::Unassigned,
                        "Unassigned",
                    );
                })
                .response
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Assignment filter")
                });
        });
        ui.add_space(4.0);
        let label = ui.label(egui::RichText::new("Search activity").size(12.0).strong());
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 42.0 - ui.spacing().item_spacing.x).max(1.0);
            let search = inputs::text(
                ui,
                &mut self.search,
                "activity_search",
                "Search applications or window titles…",
                width,
            )
            .labelled_by(label.id);
            let clear = ui.add_enabled(
                !self.search.is_empty(),
                egui::Button::new("×").min_size(egui::vec2(42.0, 42.0)),
            );
            clear.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    !self.search.is_empty(),
                    "Clear activity search",
                )
            });
            if clear.on_hover_text("Clear search").clicked() {
                self.search.clear();
                search.request_focus();
            }
        });
        let mut query = UsageQuery {
            history,
            search: self.search.clone(),
            class: self.class.clone(),
            tag: self.tag.clone(),
            assignment: self.assignment,
        };
        let any_filters = query.history.board_id.is_some()
            || query.history.task_id.is_some()
            || query.history.app.is_some()
            || !query.search.is_empty()
            || query.class != ActivityLabelFilter::All
            || query.tag != ActivityLabelFilter::All
            || query.assignment != UsageAssignment::All;
        if any_filters && ui.button("Clear filters").clicked() {
            query.search.clear();
            query.history.board_id = None;
            query.history.task_id = None;
            query.history.app = None;
            query.class = ActivityLabelFilter::All;
            query.tag = ActivityLabelFilter::All;
            query.assignment = UsageAssignment::All;
            self.search.clear();
            self.class = ActivityLabelFilter::All;
            self.tag = ActivityLabelFilter::All;
            self.assignment = UsageAssignment::All;
            self.filters.clear_selection_filters();
        }
        ui.horizontal_wrapped(|ui| {
            ui.small("Dates use this computer's local time zone.");
        });
        ui.add_space(12.0);
        if let Some(application) = usage::show(ui, snapshot, &query, colors, commands) {
            let labels = snapshot
                .state
                .application_labels
                .get(&application)
                .cloned()
                .unwrap_or_default();
            self.editor = Some(organization::ApplicationLabelsEditor::new(
                application,
                labels,
            ));
        }
        if let Some(editor) = &mut self.editor
            && editor.show(ui.ctx(), snapshot, commands)
        {
            self.editor = None;
        }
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

fn label_options(snapshot: &Snapshot) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut classes = BTreeMap::new();
    let mut tags = BTreeMap::new();
    for labels in snapshot.state.application_labels.values() {
        if let Some(class) = labels.class.as_deref() {
            classes
                .entry(class.to_lowercase())
                .or_insert_with(|| class.to_owned());
        }
        for tag in &labels.tags {
            tags.entry(tag.to_lowercase())
                .or_insert_with(|| tag.clone());
        }
    }
    (
        classes.into_values().collect(),
        tags.into_values().collect(),
    )
}

fn label_filter(
    ui: &mut egui::Ui,
    label: &str,
    id: &str,
    selected: &mut ActivityLabelFilter,
    all: &str,
    unlabelled: &str,
    options: &BTreeSet<String>,
) {
    let selected_text = match selected {
        ActivityLabelFilter::All => all.to_owned(),
        ActivityLabelFilter::Unlabelled => unlabelled.to_owned(),
        ActivityLabelFilter::Named(name) => name.clone(),
    };
    egui::ComboBox::from_id_salt(id)
        .width(135.0)
        .truncate()
        .selected_text(selected_text)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, ActivityLabelFilter::All, all);
            ui.selectable_value(selected, ActivityLabelFilter::Unlabelled, unlabelled);
            for name in options {
                ui.selectable_value(selected, ActivityLabelFilter::Named(name.clone()), name);
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, label));
}

pub(super) fn local_time(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|d| d.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "Unknown time".into())
}
