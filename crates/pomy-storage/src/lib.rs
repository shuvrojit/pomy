//! Transactional local persistence.
use pomy_core::{AppState, Session};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Data format error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Store {
    connection: Connection,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(path)?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL;",
        )?;
        let version: u32 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > 1 {
            return Err(Error::Invalid(
                "This database requires a newer Pomy version".into(),
            ));
        }
        if version == 0 {
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE app_state (id INTEGER PRIMARY KEY CHECK (id = 1), payload TEXT NOT NULL);
                CREATE TABLE sessions (id TEXT PRIMARY KEY, started_at_ms INTEGER NOT NULL, mode TEXT NOT NULL, payload TEXT NOT NULL);
                CREATE INDEX sessions_started ON sessions(started_at_ms DESC);
                PRAGMA user_version = 1;
                COMMIT;")?;
        }
        Ok(Self { connection })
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
        let state_json = serde_json::to_string(state)?;
        let transaction = self.connection.transaction()?;
        transaction.execute("INSERT INTO app_state VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload", [&state_json])?;
        for session in finished {
            transaction.execute("INSERT INTO sessions VALUES (?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, started_at_ms = excluded.started_at_ms, mode = excluded.mode",
                params![session.id.to_string(), session.started_at_ms, format!("{:?}", session.mode), serde_json::to_string(session)?])?;
        }
        transaction.commit()?;
        Ok(())
    }
    pub fn sessions(&self) -> Result<Vec<Session>> {
        let mut statement = self
            .connection
            .prepare("SELECT payload FROM sessions ORDER BY started_at_ms DESC, id")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }
}
