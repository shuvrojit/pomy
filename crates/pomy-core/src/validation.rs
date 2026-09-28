use crate::{AppState, ColumnRole, FocusTarget, Mode, Session};
use chrono::Datelike;
use std::collections::HashSet;

impl AppState {
    pub fn validate(&self) -> Result<(), String> {
        self.preferences.validate()?;
        for (application, labels) in &self.application_labels {
            if application.trim().is_empty() {
                return Err("Application names cannot be empty.".into());
            }
            labels.validate()?;
        }
        for date in self.daily_logs.keys() {
            validate_daily_log_date(date)?;
        }
        for (id, note) in &self.quick_notes {
            if id.is_nil() {
                return Err("Quick note ID cannot be nil".into());
            }
            valid_time(note.created_at_ms)?;
            valid_time(note.updated_at_ms)?;
            if note.updated_at_ms < note.created_at_ms {
                return Err("Quick note update time precedes its creation time".into());
            }
        }
        self.timer.validate_shape()?;
        let mut ids = HashSet::new();
        let mut placed = HashSet::new();
        for board in &self.boards.boards {
            if board.name.trim().is_empty() || !ids.insert(board.id) {
                return Err("Invalid or duplicate board".into());
            }
            for role in [ColumnRole::Todo, ColumnRole::InProgress, ColumnRole::Done] {
                if board.columns.iter().filter(|c| c.role == role).count() != 1 {
                    return Err("Each board needs one Todo, In Progress, and Done column".into());
                }
            }
            for column in &board.columns {
                if column.name.trim().is_empty() || !ids.insert(column.id) {
                    return Err("Invalid or duplicate column".into());
                }
                for id in &column.task_ids {
                    let task = self.boards.task(*id).ok_or("Missing task")?;
                    if !placed.insert(*id)
                        || task.id != *id
                        || task.board_id != board.id
                        || task.column_id != column.id
                        || task.title.trim().is_empty()
                    {
                        return Err("Invalid task placement".into());
                    }
                }
            }
        }
        if placed.len() != self.boards.tasks.len() {
            return Err("Some tasks are missing their columns".into());
        }
        for rule in &self.preferences.distraction_rules {
            if rule
                .board_id
                .is_some_and(|id| self.boards.board(id).is_none())
            {
                return Err("A distraction rule refers to a missing board".into());
            }
        }
        if let Some(target) = self.timer.selected_target() {
            self.validate_target(target)?;
        }
        if let Some(session) = self.timer.session() {
            self.validate_session(session)?;
        }
        Ok(())
    }
    pub fn validate_target(&self, target: &FocusTarget) -> Result<(), String> {
        if self.boards.board(target.board_id).is_none()
            || target
                .task_id
                .is_some_and(|id| self.boards.task(id).is_none())
        {
            return Err("Time refers to a missing board or task".into());
        }
        Ok(())
    }
    pub fn validate_session(&self, session: &Session) -> Result<(), String> {
        valid_time(session.started_at_ms)?;
        if let Some(end) = session.ended_at_ms {
            valid_time(end)?;
        }
        if session.duration_ms > i64::MAX as u64 {
            return Err("Session duration overflow".into());
        }
        let mut offset = 0_u64;
        for allocation in &session.allocations {
            valid_interval(allocation.started_at_ms, allocation.duration_ms)?;
            if allocation.offset_ms != offset || allocation.duration_ms == 0 {
                return Err("Invalid task time interval".into());
            }
            offset = offset
                .checked_add(allocation.duration_ms)
                .ok_or("Task duration overflow")?;
            if let Some(target) = &allocation.target {
                self.validate_target(target)?;
            }
        }
        if (session.mode == Mode::Focus && offset != session.duration_ms)
            || (session.mode != Mode::Focus && offset != 0)
        {
            return Err("Task intervals do not match the session".into());
        }
        let mut end = 0;
        for interval in &session.activities {
            valid_interval(interval.started_at_ms, interval.duration_ms)?;
            if interval.offset_ms < end || interval.duration_ms == 0 {
                return Err("Overlapping activity intervals".into());
            }
            end = interval
                .offset_ms
                .checked_add(interval.duration_ms)
                .ok_or("Activity duration overflow")?;
            if end > session.duration_ms {
                return Err("Activity extends past its session".into());
            }
            if let Some(target) = &interval.target {
                self.validate_target(target)?;
            }
        }
        Ok(())
    }
}

fn validate_daily_log_date(date: &str) -> Result<(), String> {
    let bytes = date.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes
            .iter()
            .enumerate()
            .any(|(index, byte)| !matches!(index, 4 | 7) && !byte.is_ascii_digit())
    {
        return Err("Daily log date must use YYYY-MM-DD format".into());
    }
    let parsed = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| "Daily log date is not a valid calendar date")?;
    if !(1..=9999).contains(&parsed.year()) || parsed.format("%Y-%m-%d").to_string() != date {
        return Err("Daily log date must use YYYY-MM-DD format".into());
    }
    Ok(())
}

fn valid_time(ms: i64) -> Result<(), String> {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|_| ())
        .ok_or_else(|| "Timestamp is outside the supported calendar range".into())
}

fn valid_interval(start: i64, duration: u64) -> Result<(), String> {
    valid_time(start)?;
    let duration = i64::try_from(duration).map_err(|_| "Interval duration overflow")?;
    valid_time(
        start
            .checked_add(duration)
            .ok_or("Interval timestamp overflow")?,
    )
}
