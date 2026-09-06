use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Stamp {
    pub monotonic_ms: u64,
    pub unix_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Ready,
    Running,
    Paused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PauseReason {
    Manual,
    Locked,
    Sleeping,
    SystemInterruption,
    Recovery,
    StorageError,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimerSettings {
    pub focus_minutes: u32,
}

impl Default for TimerSettings {
    fn default() -> Self {
        Self { focus_minutes: 25 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timer {
    settings: TimerSettings,
    phase: Phase,
    remaining_ms: u64,
    last: Option<Stamp>,
    pause_reason: Option<PauseReason>,
}

impl Timer {
    pub fn new(settings: TimerSettings) -> Self {
        Self {
            remaining_ms: u64::from(settings.focus_minutes) * 60_000,
            settings,
            phase: Phase::Ready,
            last: None,
            pause_reason: None,
        }
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn remaining_ms(&self) -> u64 {
        self.remaining_ms
    }
    pub fn pause_reason(&self) -> Option<PauseReason> {
        self.pause_reason
    }
    pub fn recover(&mut self) {
        if matches!(self.phase, Phase::Running | Phase::Paused) {
            self.phase = Phase::Paused;
            self.pause_reason = Some(PauseReason::Recovery);
        }
        self.last = None;
    }
    pub fn pause(&mut self, now: Stamp, reason: PauseReason) {
        self.tick(now);
        if self.phase == Phase::Running {
            self.phase = Phase::Paused;
            self.pause_reason = Some(reason);
        }
    }
    pub fn resume(&mut self, now: Stamp) -> Result<(), String> {
        if self.phase != Phase::Paused {
            return Err("Timer is not paused".into());
        }
        self.phase = Phase::Running;
        self.pause_reason = None;
        self.last = Some(now);
        Ok(())
    }
    pub fn start(&mut self, now: Stamp) -> Result<(), String> {
        if self.phase != Phase::Ready {
            return Err("Timer is already running".into());
        }
        self.phase = Phase::Running;
        self.last = Some(now);
        Ok(())
    }
    pub fn tick(&mut self, now: Stamp) {
        if self.phase == Phase::Running {
            if let Some(last) = self.last {
                if now.monotonic_ms < last.monotonic_ms
                    || now.monotonic_ms - last.monotonic_ms > 5_000
                {
                    self.phase = Phase::Paused;
                    self.pause_reason = Some(PauseReason::SystemInterruption);
                    return;
                }
                self.remaining_ms = self
                    .remaining_ms
                    .saturating_sub(now.monotonic_ms.saturating_sub(last.monotonic_ms));
            }
            self.last = Some(now);
        }
    }
}
