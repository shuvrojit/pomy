use chrono::{DateTime, Utc};
use pomy_core::{
    Activity, AppState, PauseReason, Phase, Session, SessionOutcome, Stamp, TimerSettings,
};
use pomy_platform::{Capabilities, PlatformSample};
use pomy_storage::Store;
use std::{path::Path, sync::Arc};
use uuid::Uuid;

fn capture_changed(a: &pomy_core::Preferences, b: &pomy_core::Preferences) -> bool {
    a.capture_activity != b.capture_activity
        || a.capture_titles != b.capture_titles
        || a.excluded_apps != b.excluded_apps
        || a.idle_minutes != b.idle_minutes
}

#[derive(Clone, Debug)]
pub enum Command {
    Start,
    StartFocus,
    Toggle,
    DesktopEvent(pomy_platform::DesktopEvent),
    Pause,
    Finish,
    Extend(u32),
    Unassign,
    Discard,
    Mode(pomy_core::Mode),
    AddBoard(String),
    RenameBoard {
        id: Uuid,
        name: String,
    },
    AddColumn {
        board: Uuid,
        name: String,
    },
    RenameColumn {
        id: Uuid,
        name: String,
    },
    ReorderColumn {
        board: Uuid,
        id: Uuid,
        position: usize,
    },
    RemoveColumn(Uuid),
    ArchiveTask {
        id: Uuid,
        archived: bool,
    },
    AddTask {
        board: Uuid,
        title: String,
    },
    AddTaskToColumn {
        column: Uuid,
        title: String,
    },
    EditTask {
        id: Uuid,
        title: String,
        description: String,
        estimate: u32,
    },
    AddManualTime {
        id: Uuid,
        task_id: Uuid,
        started_at_ms: i64,
        duration_minutes: u32,
    },
    FocusTask(Uuid),
    MoveTask {
        id: Uuid,
        column: Uuid,
        position: usize,
    },
    ArchiveBoard {
        id: Uuid,
        archived: bool,
    },
    ConfigureTimer(TimerSettings),
    Preferences(pomy_core::Preferences),
    SaveDailyLog {
        date: String,
        edit_id: Option<Uuid>,
        markdown: String,
    },
    SaveQuickNote {
        id: Uuid,
        markdown: String,
        edit_id: Option<Uuid>,
    },
    DeleteQuickNote(Uuid),
    SaveSettings {
        preferences: pomy_core::Preferences,
        schedule: Option<TimerSettings>,
    },
    SetApplicationLabels {
        application: String,
        labels: pomy_core::ApplicationLabels,
    },
    RetrySave,
    ExportBackup(std::path::PathBuf),
    RestoreBackup(std::path::PathBuf),
    ExportCsv {
        path: std::path::PathBuf,
        query: pomy_core::HistoryQuery,
    },
    ExportUsageCsv {
        path: std::path::PathBuf,
        query: pomy_core::HistoryQuery,
    },
    ExportFilteredUsageCsv {
        path: std::path::PathBuf,
        query: pomy_core::UsageQuery,
    },
    DeleteHistory,
    DeleteAll,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub state: AppState,
    pub history: Arc<Vec<Session>>,
    pub usage: Arc<Vec<pomy_core::UsageInterval>>,
    pub current_usage: Option<pomy_core::UsageInterval>,
    pub error: Option<String>,
    pub notice: Option<String>,
    pub capabilities: Capabilities,
    pub saved_log_edit: Option<Uuid>,
    pub saved_note_edit: Option<Uuid>,
    pub auto_backup: AutoBackupStatus,
}

#[derive(Clone, Debug, Default)]
pub struct AutoBackupStatus {
    pub last_success: Option<DateTime<Utc>>,
    pub next_due: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub in_progress: bool,
}

pub struct Engine {
    state: AppState,
    history: Arc<Vec<Session>>,
    usage: crate::usage::Usage,
    store: Store,
    pending: Vec<Session>,
    pending_log_edit: Option<Uuid>,
    saved_log_edit: Option<Uuid>,
    pending_note_edit: Option<Uuid>,
    saved_note_edit: Option<Uuid>,
    error: Option<String>,
    notice: Option<String>,
    last_checkpoint_ms: u64,
    completions: Vec<Session>,
    capabilities: Capabilities,
    locked: Option<bool>,
    event_locked: Option<bool>,
    auto_backup: crate::auto_backup::AutoBackup,
}

impl Engine {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let mut store = Store::open(path.as_ref()).map_err(|e| e.to_string())?;
        let mut state = store.load().map_err(|e| e.to_string())?;
        state.validate()?;
        state.timer.recover();
        let pending = state.timer.take_finished();
        store.commit(&state, &pending).map_err(|e| e.to_string())?;
        let history = Arc::new(store.sessions().map_err(|e| e.to_string())?);
        let usage = crate::usage::Usage::new(store.usage().map_err(|e| e.to_string())?);
        let mut auto_backup = crate::auto_backup::AutoBackup::open(path.as_ref());
        auto_backup.configure(&state.preferences.auto_backup);
        Ok(Self {
            state,
            history,
            usage,
            store,
            pending: Vec::new(),
            pending_log_edit: None,
            saved_log_edit: None,
            pending_note_edit: None,
            saved_note_edit: None,
            error: None,
            notice: None,
            last_checkpoint_ms: 0,
            completions: Vec::new(),
            capabilities: Capabilities::default(),
            locked: None,
            event_locked: None,
            auto_backup,
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state.clone(),
            history: self.history.clone(),
            usage: self.usage.history.clone(),
            current_usage: self.usage.current.clone(),
            error: self.error.clone(),
            notice: self.notice.clone(),
            capabilities: self.capabilities.clone(),
            saved_log_edit: self.saved_log_edit,
            saved_note_edit: self.saved_note_edit,
            auto_backup: self
                .auto_backup
                .status(self.state.preferences.auto_backup.interval_minutes),
        }
    }
    pub fn dispatch(&mut self, command: Command, now: Stamp) -> Result<(), String> {
        self.notice = None;
        self.usage.advance(now);
        let result = self.apply(command, now);
        if let Err(error) = &result {
            self.notice = Some(error.clone());
        }
        result
    }
    fn apply(&mut self, command: Command, now: Stamp) -> Result<(), String> {
        if self.error.is_some() && !matches!(command, Command::RetrySave | Command::DesktopEvent(_))
        {
            return Err("Resolve the storage error and retry saving before continuing".into());
        }
        if matches!(command, Command::Start | Command::StartFocus)
            && (self.locked == Some(true) || self.event_locked == Some(true))
        {
            return Err("Unlock the screen before starting".into());
        }
        match command {
            Command::DesktopEvent(event) => match event {
                pomy_platform::DesktopEvent::Pause(reason) => {
                    self.state.timer.pause(now, reason);
                    self.usage.observe(now, None);
                }
                pomy_platform::DesktopEvent::LockChanged(locked) => {
                    self.usage.observe(now, None);
                    self.event_locked = locked;
                    if locked == Some(true) {
                        self.state.timer.pause(now, PauseReason::Locked);
                    }
                }
            },
            Command::Toggle => {
                return self.apply(
                    if self.state.timer.phase() == Phase::Running {
                        Command::Pause
                    } else {
                        Command::Start
                    },
                    now,
                );
            }
            Command::Start => match self.state.timer.phase() {
                Phase::Paused => self.state.timer.resume(now)?,
                Phase::Completed => {
                    self.state.timer.next_phase()?;
                    self.state.timer.start(now)?;
                }
                _ => self.state.timer.start(now)?,
            },
            Command::StartFocus => {
                let mut timer = self.state.timer.clone();
                if timer.mode() != pomy_core::Mode::Focus
                    && matches!(timer.phase(), Phase::Running | Phase::Paused)
                {
                    timer.finish_early(now)?;
                }
                match (timer.mode(), timer.phase()) {
                    (pomy_core::Mode::Focus, Phase::Running) => {}
                    (pomy_core::Mode::Focus, Phase::Paused) => timer.resume(now)?,
                    _ => {
                        timer.set_mode(pomy_core::Mode::Focus)?;
                        timer.start(now)?;
                    }
                }
                self.state.timer = timer;
            }
            Command::Pause => self.state.timer.pause(now, PauseReason::Manual),
            Command::Finish => self.state.timer.finish_early(now)?,
            Command::Extend(minutes) => {
                let original = self.state.timer.session().map(|session| session.id);
                self.state.timer.tick(now);
                if self.state.timer.session().map(|session| session.id) == original {
                    self.state.timer.extend(minutes)?;
                }
            }
            Command::Unassign => self.state.timer.select_target(None, now),
            Command::Discard => self.state.timer.discard(),
            Command::Mode(mode) => self.state.timer.set_mode(mode)?,
            Command::AddBoard(name) => {
                self.state.boards.add_board(&name)?;
            }
            Command::RenameBoard { id, name } => {
                if name.trim().is_empty() {
                    return Err("A board name is required".into());
                }
                self.state
                    .boards
                    .boards
                    .iter_mut()
                    .find(|b| b.id == id)
                    .ok_or("Board is unavailable")?
                    .name = name.trim().into();
            }
            Command::AddColumn { board, name } => {
                self.state.boards.add_column(board, &name)?;
            }
            Command::RenameColumn { id, name } => self.state.boards.rename_column(id, &name)?,
            Command::ReorderColumn {
                board,
                id,
                position,
            } => self.state.boards.reorder_column(board, id, position)?,
            Command::RemoveColumn(id) => self.state.boards.remove_column(id)?,
            Command::ArchiveTask { id, archived } => self.state.archive_task(id, archived, now)?,
            Command::AddTask { board, title } => {
                self.state.boards.add_task(board, &title)?;
            }
            Command::AddTaskToColumn { column, title } => {
                let board = self
                    .state
                    .boards
                    .boards
                    .iter()
                    .find(|b| !b.archived && b.columns.iter().any(|c| c.id == column))
                    .ok_or("Column is unavailable")?
                    .id;
                let task = self.state.boards.add_task(board, &title)?;
                self.state.boards.move_task(task, column, usize::MAX)?;
            }
            Command::EditTask {
                id,
                title,
                description,
                estimate,
            } => self
                .state
                .boards
                .edit_task(id, &title, &description, estimate)?,
            Command::AddManualTime {
                id,
                task_id,
                started_at_ms,
                duration_minutes,
            } => {
                if id.is_nil() {
                    return Err("Time entry needs a valid identifier".into());
                }
                if !(1..=1440).contains(&duration_minutes) {
                    return Err("Duration must be between 1 and 1440 minutes".into());
                }
                let task = self
                    .state
                    .boards
                    .task(task_id)
                    .ok_or("Task is unavailable")?;
                if task.archived
                    || self
                        .state
                        .boards
                        .board(task.board_id)
                        .is_none_or(|b| b.archived)
                {
                    return Err("Restore this task and its board before adding time".into());
                }
                let duration_ms = u64::from(duration_minutes) * 60_000;
                let ended_at_ms = started_at_ms
                    .checked_add(duration_ms as i64)
                    .ok_or("Time entry is out of range")?;
                if ended_at_ms > now.unix_ms {
                    return Err("The end time must be in the past".into());
                }
                let session = Session {
                    id,
                    mode: pomy_core::Mode::Focus,
                    started_at_ms,
                    ended_at_ms: Some(ended_at_ms),
                    duration_ms,
                    outcome: SessionOutcome::Manual,
                    allocations: vec![pomy_core::Allocation {
                        target: Some(pomy_core::FocusTarget {
                            board_id: task.board_id,
                            task_id: Some(task_id),
                        }),
                        started_at_ms,
                        offset_ms: 0,
                        duration_ms,
                    }],
                    activities: Vec::new(),
                };
                self.state.validate_session(&session)?;
                if self.state.timer.session().is_some_and(|s| s.id == id) {
                    return Err("This identifier belongs to the current timer session".into());
                }
                if let Some(existing) = self
                    .history
                    .iter()
                    .chain(&self.pending)
                    .find(|s| s.id == id)
                {
                    if existing != &session {
                        return Err("A different time entry already uses this identifier".into());
                    }
                } else {
                    self.pending.push(session);
                }
            }
            Command::FocusTask(id) => self.state.focus_task(id, now)?,
            Command::MoveTask {
                id,
                column,
                position,
            } => self.state.move_task(id, column, position, now)?,
            Command::ArchiveBoard { id, archived } => {
                self.state.boards.archive_board(id, archived)?;
                if archived
                    && self
                        .state
                        .timer
                        .selected_target()
                        .is_some_and(|t| t.board_id == id)
                {
                    self.state.timer.select_target(None, now);
                }
            }
            Command::ConfigureTimer(settings) => self.state.timer.configure(settings)?,
            Command::Preferences(preferences) => {
                let mut candidate = self.state.clone();
                candidate.preferences = preferences;
                candidate.validate()?;
                candidate
                    .timer
                    .observe(Activity::Unknown("Preferences changed".into()), now);
                if capture_changed(&self.state.preferences, &candidate.preferences) {
                    self.usage.observe(now, None);
                }
                self.state = candidate;
            }
            Command::SaveDailyLog {
                date,
                edit_id,
                markdown,
            } => {
                let mut candidate = self.state.clone();
                candidate.daily_logs.insert(date.clone(), markdown.clone());
                candidate.validate()?;
                if markdown.is_empty() {
                    candidate.daily_logs.remove(&date);
                }
                self.state = candidate;
                if edit_id.is_some() {
                    self.pending_log_edit = edit_id;
                }
            }
            Command::SaveQuickNote {
                id,
                markdown,
                edit_id,
            } => {
                if id.is_nil() {
                    return Err("Quick note ID cannot be nil".into());
                }
                let mut candidate = self.state.clone();
                let previous = candidate.quick_notes.get(&id);
                let created_at_ms = previous.map_or(now.unix_ms, |note| note.created_at_ms);
                let updated_at_ms =
                    previous.map_or(now.unix_ms, |note| note.updated_at_ms.max(now.unix_ms));
                candidate.quick_notes.insert(
                    id,
                    pomy_core::QuickNote {
                        markdown,
                        created_at_ms,
                        updated_at_ms,
                    },
                );
                candidate.validate()?;
                self.state = candidate;
                if edit_id.is_some() {
                    self.pending_note_edit = edit_id;
                }
            }
            Command::DeleteQuickNote(id) => {
                self.state.quick_notes.remove(&id);
            }
            Command::SetApplicationLabels {
                application,
                labels,
            } => {
                if application.trim().is_empty() {
                    return Err("Application names cannot be empty.".into());
                }
                let labels = pomy_core::ApplicationLabels::new(
                    labels.class.as_deref().unwrap_or_default(),
                    labels.tags,
                )?;
                if labels == pomy_core::ApplicationLabels::default() {
                    self.state.application_labels.remove(&application);
                } else {
                    self.state.application_labels.insert(application, labels);
                }
            }
            Command::SaveSettings {
                preferences,
                schedule,
            } => {
                let mut candidate = self.state.clone();
                if let Some(schedule) = schedule {
                    candidate.timer.configure(schedule)?;
                }
                if candidate.preferences != preferences {
                    candidate.preferences = preferences;
                    candidate
                        .timer
                        .observe(Activity::Unknown("Preferences changed".into()), now);
                }
                candidate.validate()?;
                if capture_changed(&self.state.preferences, &candidate.preferences) {
                    self.usage.observe(now, None);
                }
                self.state = candidate;
            }
            Command::RetrySave => {}
            Command::ExportBackup(path) => {
                self.persist(now)?;
                let json = self.store.export_json().map_err(|e| e.to_string())?;
                crate::data::write_export(&path, json.as_bytes(), "json")?;
                self.notice = Some(format!("Backup saved to {}", path.display()));
                return Ok(());
            }
            Command::RestoreBackup(path) => {
                if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 256 * 1024 * 1024 {
                    return Err("Backup exceeds the 256 MiB import limit".into());
                }
                let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
                self.persist(now)?;
                let result = self.store.restore_json(&json).map_err(|e| e.to_string())?;
                self.reload()?;
                self.notice = Some(format!(
                    "Backup restored. Previous data saved to {}",
                    result.previous_backup.display()
                ));
                return Ok(());
            }
            Command::ExportCsv { path, query } => {
                let bytes = crate::data::csv(&self.state, &query.select(&self.history))?;
                crate::data::write_export(&path, &bytes, "csv")?;
                self.notice = Some(format!("CSV saved to {}", path.display()));
                return Ok(());
            }
            Command::ExportUsageCsv { path, query } => {
                self.persist(now)?;
                let usage: Vec<_> = self
                    .usage
                    .history
                    .iter()
                    .chain(self.usage.current.iter())
                    .cloned()
                    .collect();
                let bytes = crate::data::usage_csv(&self.state, &query.select_usage(&usage))?;
                crate::data::write_export(&path, &bytes, "csv")?;
                self.notice = Some(format!("Application usage saved to {}", path.display()));
                return Ok(());
            }
            Command::ExportFilteredUsageCsv { path, query } => {
                self.persist(now)?;
                let usage: Vec<_> = self
                    .usage
                    .history
                    .iter()
                    .chain(self.usage.current.iter())
                    .cloned()
                    .collect();
                let selected = query.select(&usage, &self.state.application_labels);
                let bytes = crate::data::usage_csv(&self.state, &selected)?;
                crate::data::write_export(&path, &bytes, "csv")?;
                self.notice = Some(format!("Application usage saved to {}", path.display()));
                return Ok(());
            }
            Command::DeleteHistory => {
                self.store.delete_history().map_err(|e| e.to_string())?;
                self.reload()?;
                self.notice = Some("Session and application usage history deleted. Exported backup files are separate and remain where you saved them.".into());
                return Ok(());
            }
            Command::DeleteAll => {
                self.store.delete_all().map_err(|e| e.to_string())?;
                self.reload()?;
                self.notice = Some("Application data reset. Exported backup files are separate and remain where you saved them.".into());
                return Ok(());
            }
        }
        self.usage.context(&self.state.timer);
        self.persist(now)
    }
    pub fn tick(&mut self, now: Stamp, sample: Option<PlatformSample>) -> Result<(), String> {
        let before = self.state.timer.phase();
        if self.event_locked == Some(true) {
            self.state.timer.pause(now, PauseReason::Locked);
        }
        let activity = if let Some(sample) = sample {
            if sample.locked == Some(true) {
                self.state.timer.pause(now, PauseReason::Locked);
            } else if self.locked.is_some() && sample.locked.is_none() {
                self.state.timer.pause(now, PauseReason::SystemInterruption);
            }
            self.locked = sample.locked;
            self.capabilities = sample.capabilities;
            self.state.preferences.protect(sample.activity)
        } else {
            Activity::Unknown("Waiting for an activity observation".into())
        };
        self.usage.observe(
            now,
            (self.error.is_none()
                && self.state.preferences.capture_activity
                && self.event_locked != Some(true)
                && self.locked != Some(true))
            .then(|| activity.clone()),
        );
        self.state.timer.observe(activity, now);
        self.usage.context(&self.state.timer);
        self.pending.extend(self.state.timer.take_finished());
        if self.error.is_none()
            && (!self.pending.is_empty()
                || before != self.state.timer.phase()
                || ((self.state.timer.phase() == Phase::Running || self.usage.has_changes())
                    && now.monotonic_ms.saturating_sub(self.last_checkpoint_ms) >= 5_000))
        {
            self.persist(now)?;
        }
        let settings = self.state.preferences.auto_backup.clone();
        let backup_json =
            if self.error.is_none() && self.auto_backup.should_start(&settings, now.unix_ms) {
                Some(self.store.export_json().map_err(|error| error.to_string()))
            } else {
                None
            };
        self.auto_backup.tick(&settings, now.unix_ms, backup_json);
        Ok(())
    }
    pub fn take_completions(&mut self) -> Vec<Session> {
        std::mem::take(&mut self.completions)
    }
    fn reload(&mut self) -> Result<(), String> {
        self.state = self.store.load().map_err(|e| e.to_string())?;
        self.history = Arc::new(self.store.sessions().map_err(|e| e.to_string())?);
        self.usage = crate::usage::Usage::new(self.store.usage().map_err(|e| e.to_string())?);
        self.pending.clear();
        self.completions.clear();
        self.auto_backup.invalidate();
        self.auto_backup
            .configure(&self.state.preferences.auto_backup);
        Ok(())
    }
    fn persist(&mut self, now: Stamp) -> Result<(), String> {
        self.pending.extend(self.state.timer.take_finished());
        if let Err(error) =
            self.store
                .commit_with_usage(&self.state, &self.pending, &self.usage.writes())
        {
            self.state.timer.pause(now, PauseReason::StorageError);
            self.usage.observe(now, None);
            self.usage.context(&self.state.timer);
            self.error = Some(error.to_string());
            return Err(error.to_string());
        }
        self.usage.saved();
        if let Some(edit_id) = self.pending_log_edit.take() {
            self.saved_log_edit = Some(edit_id);
        }
        if let Some(edit_id) = self.pending_note_edit.take() {
            self.saved_note_edit = Some(edit_id);
        }
        self.auto_backup
            .configure(&self.state.preferences.auto_backup);
        if !self.pending.is_empty() {
            self.history = Arc::new(self.store.sessions().map_err(|e| e.to_string())?);
            self.completions.extend(
                self.pending
                    .iter()
                    .filter(|s| s.outcome == SessionOutcome::Completed)
                    .cloned(),
            );
            self.pending.clear();
        }
        self.error = None;
        self.last_checkpoint_ms = now.monotonic_ms;
        Ok(())
    }
}
