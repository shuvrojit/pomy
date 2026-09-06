//! Timer, task accounting, and activity reporting domain.
mod timer;
pub use timer::*;
mod boards;
pub use boards::*;
mod activity;
pub use activity::*;
mod preferences;
pub use preferences::*;
mod validation;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AppState {
    pub boards: BoardBook,
    pub timer: Timer,
    #[serde(default)]
    pub preferences: Preferences,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            boards: BoardBook::default(),
            timer: Timer::new(TimerSettings::default()),
            preferences: Preferences::default(),
        }
    }
}
