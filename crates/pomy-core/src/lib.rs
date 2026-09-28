//! Timer, task accounting, and activity reporting domain.
mod timer;
pub use timer::*;
mod boards;
pub use boards::*;
mod activity;
pub use activity::*;
mod preferences;
pub use preferences::*;
mod history;
mod usage;
pub use usage::{
    ActivityLabelFilter, ApplicationLabels, UsageAssignment, UsageInterval, UsageQuery,
};
mod validation;
pub use history::HistoryQuery;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AppState {
    pub boards: BoardBook,
    pub timer: Timer,
    #[serde(default)]
    pub preferences: Preferences,
    #[serde(default)]
    pub daily_logs: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub quick_notes: std::collections::BTreeMap<uuid::Uuid, QuickNote>,
    #[serde(default)]
    pub application_labels: std::collections::BTreeMap<String, ApplicationLabels>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QuickNote {
    pub markdown: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            boards: BoardBook::default(),
            timer: Timer::new(TimerSettings::default()),
            preferences: Preferences::default(),
            daily_logs: std::collections::BTreeMap::new(),
            quick_notes: std::collections::BTreeMap::new(),
            application_labels: std::collections::BTreeMap::new(),
        }
    }
}

impl AppState {
    pub fn focus_task(&mut self, id: uuid::Uuid, now: Stamp) -> Result<(), String> {
        let task = self
            .boards
            .task(id)
            .filter(|t| !t.archived)
            .ok_or("Task is unavailable")?;
        let board_id = task.board_id;
        let column = self
            .boards
            .role_column(board_id, ColumnRole::InProgress)
            .ok_or("In Progress column is unavailable")?;
        self.boards.move_task(id, column, usize::MAX)?;
        self.timer.select_target(
            Some(FocusTarget {
                board_id,
                task_id: Some(id),
            }),
            now,
        );
        Ok(())
    }
    pub fn move_task(
        &mut self,
        id: uuid::Uuid,
        column_id: uuid::Uuid,
        position: usize,
        now: Stamp,
    ) -> Result<(), String> {
        self.boards.move_task(id, column_id, position)?;
        if self.timer.selected_target().and_then(|t| t.task_id) == Some(id) {
            let board_id = self.boards.task(id).ok_or("Task is unavailable")?.board_id;
            let done = self.boards.role_column(board_id, ColumnRole::Done) == Some(column_id);
            let target = if done {
                None
            } else {
                Some(FocusTarget {
                    board_id,
                    task_id: Some(id),
                })
            };
            self.timer.select_target(target, now);
        }
        Ok(())
    }
    pub fn archive_task(
        &mut self,
        id: uuid::Uuid,
        archived: bool,
        now: Stamp,
    ) -> Result<(), String> {
        self.boards.archive_task(id, archived)?;
        if archived && self.timer.selected_target().and_then(|t| t.task_id) == Some(id) {
            self.timer.select_target(None, now);
        }
        Ok(())
    }
}
