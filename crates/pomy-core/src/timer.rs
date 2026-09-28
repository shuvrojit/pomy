use crate::{Activity, ActivityInterval};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Stamp {
    /// Monotonic time while the computer is awake, excluding system suspend.
    pub monotonic_ms: u64,
    pub unix_ms: i64,
    /// Matching suspend-inclusive monotonic reading, when the OS provides it.
    /// Older checkpoints omit this; recovery pauses them before any elapsed time
    /// is counted, and an explicit resume supplies fresh readings.
    #[serde(default)]
    pub continuous_ms: Option<u64>,
}

impl Stamp {
    /// Elapsed awake time, or None for a backwards clock or missed suspend.
    /// Scheduling delays advance both monotonic clocks together. Sleep advances
    /// only the continuous clock. Calendar corrections never affect this check.
    pub fn elapsed_since(self, earlier: Self) -> Option<u64> {
        let elapsed = self.monotonic_ms.checked_sub(earlier.monotonic_ms)?;
        if let (Some(now), Some(before)) = (self.continuous_ms, earlier.continuous_ms) {
            let continuous_elapsed = now.checked_sub(before)?;
            if continuous_elapsed.saturating_sub(elapsed) > 5_000 {
                return None;
            }
        }
        Some(elapsed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Ready,
    Running,
    Paused,
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Focus,
    ShortBreak,
    LongBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionOutcome {
    InProgress,
    Completed,
    Partial,
    /// Time entered by the user, without a timer or recorded application activity.
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    pub mode: Mode,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub duration_ms: u64,
    pub outcome: SessionOutcome,
    pub allocations: Vec<Allocation>,
    #[serde(default)]
    pub activities: Vec<ActivityInterval>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusTarget {
    pub board_id: Uuid,
    pub task_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allocation {
    pub target: Option<FocusTarget>,
    pub started_at_ms: i64,
    pub offset_ms: u64,
    pub duration_ms: u64,
}

impl Session {
    pub fn time_for_task(&self, task_id: Uuid) -> u64 {
        self.allocations
            .iter()
            .filter(|a| a.target.as_ref().and_then(|t| t.task_id) == Some(task_id))
            .map(|a| a.duration_ms)
            .sum()
    }
    pub fn unassigned_ms(&self) -> u64 {
        self.allocations
            .iter()
            .filter(|a| a.target.as_ref().and_then(|t| t.task_id).is_none())
            .map(|a| a.duration_ms)
            .sum()
    }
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerSettings {
    pub focus_minutes: u32,
    pub short_break_minutes: u32,
    pub long_break_minutes: u32,
    pub long_break_every: u32,
    #[serde(default)]
    pub auto_start: bool,
}

impl Default for TimerSettings {
    fn default() -> Self {
        Self {
            focus_minutes: 25,
            short_break_minutes: 5,
            long_break_minutes: 15,
            long_break_every: 4,
            auto_start: false,
        }
    }
}

impl TimerSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=180).contains(&self.focus_minutes)
            || !(1..=60).contains(&self.short_break_minutes)
            || !(1..=60).contains(&self.long_break_minutes)
            || !(1..=12).contains(&self.long_break_every)
        {
            return Err("Focus must be 1–180 minutes, breaks 1–60, and cycle length 1–12".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Timer {
    settings: TimerSettings,
    phase: Phase,
    remaining_ms: u64,
    last: Option<Stamp>,
    pause_reason: Option<PauseReason>,
    mode: Mode,
    session: Option<Session>,
    finished: Vec<Session>,
    completed_focuses: u32,
    selected_target: Option<FocusTarget>,
    #[serde(default)]
    observation: Activity,
}

impl Timer {
    pub(crate) fn validate_shape(&self) -> Result<(), String> {
        self.settings.validate()?;
        let active = matches!(self.phase, Phase::Running | Phase::Paused);
        if active != self.session.is_some()
            || self.remaining_ms > i64::MAX as u64
            || (active && self.remaining_ms == 0)
            || (self.phase == Phase::Ready && self.remaining_ms != self.duration())
        {
            return Err("Invalid timer checkpoint".into());
        }
        if let Some(session) = &self.session
            && (session.mode != self.mode
                || session.outcome != SessionOutcome::InProgress
                || session.ended_at_ms.is_some())
        {
            return Err("Invalid active session checkpoint".into());
        }
        Ok(())
    }
    pub fn configure(&mut self, settings: TimerSettings) -> Result<(), String> {
        settings.validate()?;
        if matches!(self.phase, Phase::Running | Phase::Paused) {
            return Err("Stop the timer before changing its schedule".into());
        }
        self.settings = settings;
        self.remaining_ms = self.duration();
        Ok(())
    }
    pub fn new(settings: TimerSettings) -> Self {
        Self {
            remaining_ms: u64::from(settings.focus_minutes) * 60_000,
            settings,
            phase: Phase::Ready,
            last: None,
            pause_reason: None,
            mode: Mode::Focus,
            session: None,
            finished: Vec::new(),
            completed_focuses: 0,
            selected_target: None,
            observation: Activity::default(),
        }
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn selected_target(&self) -> Option<&FocusTarget> {
        self.selected_target.as_ref()
    }
    pub fn select_target(&mut self, target: Option<FocusTarget>, now: Stamp) {
        self.tick(now);
        self.selected_target = target;
    }
    pub fn observe(&mut self, activity: Activity, now: Stamp) {
        self.tick(now);
        self.observation = activity;
    }
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }
    pub fn settings(&self) -> &TimerSettings {
        &self.settings
    }
    pub fn completed_focuses(&self) -> u32 {
        self.completed_focuses
    }
    pub fn take_finished(&mut self) -> Vec<Session> {
        std::mem::take(&mut self.finished)
    }
    pub fn next_mode(&self) -> Mode {
        match self.mode {
            Mode::Focus
                if self.completed_focuses > 0
                    && self
                        .completed_focuses
                        .is_multiple_of(self.settings.long_break_every.max(1)) =>
            {
                Mode::LongBreak
            }
            Mode::Focus => Mode::ShortBreak,
            _ => Mode::Focus,
        }
    }
    fn duration(&self) -> u64 {
        u64::from(match self.mode {
            Mode::Focus => self.settings.focus_minutes,
            Mode::ShortBreak => self.settings.short_break_minutes,
            Mode::LongBreak => self.settings.long_break_minutes,
        }) * 60_000
    }
    pub fn next_phase(&mut self) -> Result<(), String> {
        if self.phase != Phase::Completed {
            return Err("Finish the current phase first".into());
        }
        self.mode = self.next_mode();
        self.phase = Phase::Ready;
        self.remaining_ms = self.duration();
        Ok(())
    }
    pub fn set_mode(&mut self, mode: Mode) -> Result<(), String> {
        if matches!(self.phase, Phase::Running | Phase::Paused) {
            return Err("Stop the timer before switching modes".into());
        }
        self.mode = mode;
        self.discard();
        Ok(())
    }
    pub fn discard(&mut self) {
        self.session = None;
        self.phase = Phase::Ready;
        self.pause_reason = None;
        self.last = None;
        self.remaining_ms = self.duration();
    }
    pub fn extend(&mut self, minutes: u32) -> Result<(), String> {
        if !matches!(self.phase, Phase::Running | Phase::Paused) {
            return Err("Start a timer before extending it".into());
        }
        if !matches!(minutes, 5 | 10) {
            return Err("Extend by five or ten minutes".into());
        }
        self.remaining_ms = self
            .remaining_ms
            .saturating_add(u64::from(minutes) * 60_000);
        Ok(())
    }
    pub fn finish_early(&mut self, now: Stamp) -> Result<(), String> {
        let original = self.session.as_ref().map(|s| s.id);
        self.tick(now);
        if self.phase == Phase::Completed || self.session.as_ref().map(|s| s.id) != original {
            return Ok(());
        }
        let Some(mut session) = self.session.take() else {
            return Err("No active session".into());
        };
        if session.duration_ms > 0 {
            session.ended_at_ms = Some(now.unix_ms);
            session.outcome = SessionOutcome::Partial;
            self.finished.push(session);
        }
        self.phase = Phase::Completed;
        self.pause_reason = None;
        Ok(())
    }
    pub fn remaining_ms(&self) -> u64 {
        self.remaining_ms
    }
    /// Monotonic end of the current running phase, for time-bound task attribution.
    pub fn running_deadline_ms(&self) -> Option<u64> {
        (self.phase == Phase::Running)
            .then(|| {
                self.last
                    .map(|last| last.monotonic_ms.saturating_add(self.remaining_ms))
            })
            .flatten()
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
        self.observation = Activity::Unknown("Recovered session".into());
    }
    pub fn pause(&mut self, now: Stamp, reason: PauseReason) {
        self.tick(now);
        if self.phase == Phase::Running {
            self.phase = Phase::Paused;
            self.pause_reason = Some(reason);
            self.observation = Activity::Unknown("Paused".into());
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
        self.observation = Activity::Unknown("Waiting for an activity observation".into());
        self.last = Some(now);
        self.session = Some(Session {
            id: Uuid::new_v4(),
            mode: self.mode,
            started_at_ms: now.unix_ms,
            ended_at_ms: None,
            duration_ms: 0,
            outcome: SessionOutcome::InProgress,
            allocations: Vec::new(),
            activities: Vec::new(),
        });
        Ok(())
    }
    pub fn tick(&mut self, now: Stamp) {
        if self.phase == Phase::Running {
            if let Some(last) = self.last {
                let Some(elapsed) = now.elapsed_since(last) else {
                    self.phase = Phase::Paused;
                    self.pause_reason = Some(PauseReason::SystemInterruption);
                    self.observation = Activity::Unknown("System interruption".into());
                    return;
                };
                if elapsed > 5_000 {
                    self.observation = Activity::Unknown("Activity observation delayed".into());
                }
                let elapsed = elapsed.min(self.remaining_ms);
                self.remaining_ms -= elapsed;
                if let Some(session) = self.session.as_mut() {
                    if self.mode == Mode::Focus && elapsed > 0 {
                        if let Some(a) = session.activities.last_mut().filter(|a| {
                            a.activity == self.observation
                                && a.target == self.selected_target
                                && a.started_at_ms + a.duration_ms as i64 == last.unix_ms
                        }) {
                            a.duration_ms += elapsed;
                        } else {
                            session.activities.push(ActivityInterval {
                                activity: self.observation.clone(),
                                target: self.selected_target.clone(),
                                started_at_ms: last.unix_ms,
                                offset_ms: session.duration_ms,
                                duration_ms: elapsed,
                            });
                        }
                        if let Some(a) = session.allocations.last_mut().filter(|a| {
                            a.target == self.selected_target
                                && a.started_at_ms + a.duration_ms as i64 == last.unix_ms
                        }) {
                            a.duration_ms += elapsed;
                        } else {
                            session.allocations.push(Allocation {
                                target: self.selected_target.clone(),
                                started_at_ms: last.unix_ms,
                                offset_ms: session.duration_ms,
                                duration_ms: elapsed,
                            });
                        }
                    }
                    session.duration_ms += elapsed;
                }
                if self.remaining_ms == 0 {
                    if let Some(mut session) = self.session.take() {
                        session.ended_at_ms = Some(last.unix_ms + elapsed as i64);
                        session.outcome = SessionOutcome::Completed;
                        self.finished.push(session);
                    }
                    if self.mode == Mode::Focus {
                        self.completed_focuses = self.completed_focuses.saturating_add(1);
                    }
                    self.phase = Phase::Completed;
                }
            }
            self.last = Some(now);
            if self.phase == Phase::Completed && self.settings.auto_start {
                let _ = self.next_phase();
                let _ = self.start(now);
            }
        }
    }
}
