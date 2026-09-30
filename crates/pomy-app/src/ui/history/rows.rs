use super::cache;
use crate::Snapshot;
use eframe::egui;
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Rows {
    data: Option<Arc<cache::Data>>,
    style: Option<Arc<egui::Style>>,
    width: f32,
    scale: f32,
    tasks: Vec<(Uuid, Uuid, String, u32)>,
    measured: HashMap<egui::Id, egui::Rect>,
    full_layout: bool,
    focused: Option<egui::Rect>,
}

impl Rows {
    pub fn prepare(&mut self, ui: &egui::Ui, data: &Arc<cache::Data>, snapshot: &Snapshot) {
        let style = ui.ctx().global_style();
        let tasks = &snapshot.state.boards.tasks;
        let same_tasks =
            self.tasks.len() == tasks.len()
                && self.tasks.iter().zip(tasks.values()).all(
                    |((id, board, title, estimate), task)| {
                        *id == task.id
                            && *board == task.board_id
                            && *title == task.title
                            && *estimate == task.estimate_minutes
                    },
                );
        if !self
            .data
            .as_ref()
            .is_some_and(|previous| Arc::ptr_eq(previous, data))
            || !self
                .style
                .as_ref()
                .is_some_and(|previous| **previous == *style)
            || self.width != ui.available_width()
            || self.scale != ui.ctx().pixels_per_point()
            || !same_tasks
        {
            self.measured.clear();
            self.data = Some(data.clone());
            self.style = Some(style);
            self.width = ui.available_width();
            self.scale = ui.ctx().pixels_per_point();
            self.tasks = tasks
                .values()
                .map(|task| {
                    (
                        task.id,
                        task.board_id,
                        task.title.clone(),
                        task.estimate_minutes,
                    )
                })
                .collect();
        }
        // Keep off-screen controls in the accessibility tree, and register all
        // tab stops when keyboard traversal is requested. Ordinary pointer
        // scrolling can reuse measured space without rebuilding hidden widgets.
        self.full_layout = ui.ctx().accesskit_node_builder(ui.id(), |_| ()).is_some()
            || ui.input(|input| input.key_pressed(egui::Key::Tab));
        self.focused = ui
            .ctx()
            .memory(|memory| memory.focused())
            .and_then(|id| ui.ctx().read_response(id))
            .map(|response| response.rect);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, id: egui::Id, add: impl FnOnce(&mut egui::Ui)) {
        if let Some(previous) = self.measured.get(&id) {
            let rect = egui::Rect::from_min_size(ui.next_widget_position(), previous.size());
            if !self.full_layout
                && !ui.is_rect_visible(rect)
                && !self.focused.is_some_and(|focus| previous.intersects(focus))
            {
                // scope_builder and allocate_space advance exactly one auto ID,
                // keeping following controls stable as rows enter/leave view.
                let (_, rect) = ui.allocate_space(previous.size());
                self.measured.insert(id, rect);
                return;
            }
        }
        let response = ui
            .scope_builder(egui::UiBuilder::new().id_salt(id), add)
            .response;
        self.measured.insert(id, response.rect);
    }
}
