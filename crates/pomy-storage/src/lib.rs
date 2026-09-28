//! Transactional local persistence.
use pomy_core::{AppState, Phase, Session, SessionOutcome, UsageInterval};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Data format error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Store {
    connection: Connection,
    path: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Backup {
    version: u32,
    state: AppState,
    sessions: Vec<Session>,
    #[serde(default)]
    usage: Vec<UsageInterval>,
}

pub struct RestoreResult {
    pub previous_backup: PathBuf,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(&path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA secure_delete = ON;",
        )?;
        let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > 2 {
            return Err(Error::Invalid(
                "This database requires a newer Pomy version".into(),
            ));
        }
        if version == 0 {
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS app_state (id INTEGER PRIMARY KEY CHECK (id = 1), payload TEXT NOT NULL);
                CREATE TABLE IF NOT EXISTS sessions (id TEXT PRIMARY KEY, started_at_ms INTEGER NOT NULL, mode TEXT NOT NULL, payload TEXT NOT NULL);
                CREATE INDEX IF NOT EXISTS sessions_started ON sessions(started_at_ms DESC);
                PRAGMA user_version = 1;
                COMMIT;")?;
        }
        if version < 2 {
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS app_usage (id TEXT PRIMARY KEY, started_at_ms INTEGER NOT NULL, payload TEXT NOT NULL);
                CREATE INDEX IF NOT EXISTS app_usage_started ON app_usage(started_at_ms ASC, id);
                PRAGMA user_version = 2;
                COMMIT;")?;
        }
        Ok(Self {
            connection,
            path: path.as_ref().to_path_buf(),
        })
    }
    pub fn load(&self) -> Result<AppState> {
        let payload: Option<String> = self
            .connection
            .query_row("SELECT payload FROM app_state WHERE id = 1", [], |row| {
                row.get(0)
            })
            .optional()?;
        payload
            .map(|json| serde_json::from_str(&json).map_err(Error::from))
            .unwrap_or_else(|| Ok(AppState::default()))
    }
    pub fn commit(&mut self, state: &AppState, finished: &[Session]) -> Result<()> {
        self.commit_with_usage(state, finished, &[])
    }
    pub fn commit_with_usage(
        &mut self,
        state: &AppState,
        finished: &[Session],
        usage: &[UsageInterval],
    ) -> Result<()> {
        state.validate().map_err(Error::Invalid)?;
        for session in finished {
            state.validate_session(session).map_err(Error::Invalid)?;
        }
        for interval in usage {
            state.validate_usage(interval).map_err(Error::Invalid)?;
        }
        let state_json = serde_json::to_string(state)?;
        let transaction = self.connection.transaction()?;
        transaction.execute("INSERT INTO app_state VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload", [&state_json])?;
        for session in finished {
            transaction.execute("INSERT INTO sessions VALUES (?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, started_at_ms = excluded.started_at_ms, mode = excluded.mode",
                params![session.id.to_string(), session.started_at_ms, format!("{:?}", session.mode), serde_json::to_string(session)?])?;
        }
        for interval in usage {
            transaction.execute("INSERT INTO app_usage VALUES (?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, started_at_ms = excluded.started_at_ms",
                params![interval.id.to_string(), interval.started_at_ms, serde_json::to_string(interval)?])?;
        }
        transaction.commit()?;
        Ok(())
    }
    pub fn usage(&self) -> Result<Vec<UsageInterval>> {
        let mut statement = self
            .connection
            .prepare("SELECT payload FROM app_usage ORDER BY started_at_ms ASC, id")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }
    pub fn sessions(&self) -> Result<Vec<Session>> {
        let mut statement = self
            .connection
            .prepare("SELECT payload FROM sessions ORDER BY started_at_ms DESC, id")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }
    pub fn export_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(&Backup {
            version: 2,
            state: self.load()?,
            sessions: self.sessions()?,
            usage: self.usage()?,
        })?)
    }
    pub fn delete_history(&mut self) -> Result<()> {
        let mut state = self.stopped_state()?;
        state.timer = pomy_core::Timer::new(state.timer.settings().clone());
        self.replace_without_history(&state)
    }
    pub fn delete_all(&mut self) -> Result<()> {
        self.stopped_state()?;
        self.replace_without_history(&AppState::default())
    }
    fn stopped_state(&self) -> Result<AppState> {
        let state = self.load()?;
        if matches!(state.timer.phase(), Phase::Running | Phase::Paused) {
            return Err(Error::Invalid(
                "Finish or discard the timer before deleting data".into(),
            ));
        }
        Ok(state)
    }
    fn replace_without_history(&mut self, state: &AppState) -> Result<()> {
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM sessions", [])?;
        transaction.execute("DELETE FROM app_usage", [])?;
        transaction.execute("INSERT INTO app_state VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload", [serde_json::to_string(state)?])?;
        transaction.commit()?;
        self.connection
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }
    pub fn restore_json(&mut self, json: &str) -> Result<RestoreResult> {
        if matches!(self.load()?.timer.phase(), Phase::Running | Phase::Paused) {
            return Err(Error::Invalid(
                "Stop the timer before restoring a backup".into(),
            ));
        }
        let mut backup: Backup = serde_json::from_str(json)?;
        if !matches!(backup.version, 1 | 2) {
            return Err(Error::Invalid("Unsupported backup version".into()));
        }
        if !backup.state.timer.take_finished().is_empty() {
            return Err(Error::Invalid(
                "Backups cannot contain pending session writes".into(),
            ));
        }
        backup.state.validate().map_err(Error::Invalid)?;
        let mut ids = std::collections::HashSet::new();
        if let Some(active) = backup.state.timer.session() {
            ids.insert(active.id);
        }
        for session in &backup.sessions {
            if !ids.insert(session.id)
                || session.outcome == SessionOutcome::InProgress
                || session.ended_at_ms.is_none()
            {
                return Err(Error::Invalid(
                    "Invalid or duplicate historical session".into(),
                ));
            }
            backup
                .state
                .validate_session(session)
                .map_err(Error::Invalid)?;
        }
        let mut usage_ids = std::collections::HashSet::new();
        for interval in &backup.usage {
            if !usage_ids.insert(interval.id) {
                return Err(Error::Invalid("Duplicate usage interval ID".into()));
            }
            backup
                .state
                .validate_usage(interval)
                .map_err(Error::Invalid)?;
        }
        backup.state.timer.recover();
        let previous_backup = self
            .path
            .with_extension(format!("before-restore-{}.json", uuid::Uuid::new_v4()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&previous_backup)?;
        file.write_all(self.export_json()?.as_bytes())?;
        file.sync_all()?;
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM sessions", [])?;
        transaction.execute("DELETE FROM app_usage", [])?;
        transaction.execute("INSERT INTO app_state VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload", [serde_json::to_string(&backup.state)?])?;
        for session in backup.sessions {
            transaction.execute(
                "INSERT INTO sessions VALUES (?1, ?2, ?3, ?4)",
                params![
                    session.id.to_string(),
                    session.started_at_ms,
                    format!("{:?}", session.mode),
                    serde_json::to_string(&session)?
                ],
            )?;
        }
        for interval in backup.usage {
            transaction.execute(
                "INSERT INTO app_usage VALUES (?1, ?2, ?3)",
                params![
                    interval.id.to_string(),
                    interval.started_at_ms,
                    serde_json::to_string(&interval)?
                ],
            )?;
        }
        transaction.commit()?;
        Ok(RestoreResult { previous_backup })
    }
}
