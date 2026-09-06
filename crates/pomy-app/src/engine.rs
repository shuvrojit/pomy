use pomy_core::{AppState, PauseReason, Phase, Session, Stamp};
use pomy_storage::Store;
use std::{path::Path, sync::Arc};

#[derive(Clone, Debug)]
pub enum Command {
    Start,
    Pause,
    Finish,
    AddBoard(String),
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub state: AppState,
    pub history: Arc<Vec<Session>>,
    pub error: Option<String>,
}

pub struct Engine {
    state: AppState,
    history: Arc<Vec<Session>>,
    store: Store,
    pending: Vec<Session>,
    error: Option<String>,
}

impl Engine {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let mut store = Store::open(path).map_err(|e| e.to_string())?;
        let mut state = store.load().map_err(|e| e.to_string())?;
        state.validate()?;
        state.timer.recover();
        let pending = state.timer.take_finished();
        store.commit(&state, &pending).map_err(|e| e.to_string())?;
        let history = Arc::new(store.sessions().map_err(|e| e.to_string())?);
        Ok(Self {
            state,
            history,
            store,
            pending: Vec::new(),
            error: None,
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            state: self.state.clone(),
            history: self.history.clone(),
            error: self.error.clone(),
        }
    }
    pub fn dispatch(&mut self, command: Command, now: Stamp) -> Result<(), String> {
        match command {
            Command::Start => match self.state.timer.phase() {
                Phase::Paused => self.state.timer.resume(now)?,
                Phase::Completed => {
                    self.state.timer.next_phase()?;
                    self.state.timer.start(now)?;
                }
                _ => self.state.timer.start(now)?,
            },
            Command::Pause => self.state.timer.pause(now, PauseReason::Manual),
            Command::Finish => self.state.timer.finish_early(now)?,
            Command::AddBoard(name) => {
                self.state.boards.add_board(&name)?;
            }
        }
        self.persist(now)
    }
    fn persist(&mut self, now: Stamp) -> Result<(), String> {
        self.pending.extend(self.state.timer.take_finished());
        if let Err(error) = self.store.commit(&self.state, &self.pending) {
            self.state.timer.pause(now, PauseReason::StorageError);
            self.error = Some(error.to_string());
            return Err(error.to_string());
        }
        if !self.pending.is_empty() {
            self.history = Arc::new(self.store.sessions().map_err(|e| e.to_string())?);
            self.pending.clear();
        }
        self.error = None;
        Ok(())
    }
}
