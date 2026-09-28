use pomy_core::{Activity, FocusTarget, Mode, Phase, Stamp, Timer, UsageInterval};
use std::sync::Arc;

/// Keeps the live interval separate so ordinary heartbeats do not clone history.
pub(crate) struct Usage {
    pub history: Arc<Vec<UsageInterval>>,
    pub current: Option<UsageInterval>,
    pending: Vec<UsageInterval>,
    last: Option<Stamp>,
    observation: Option<Activity>,
    target: Option<FocusTarget>,
    deadline: Option<u64>,
    dirty: bool,
}

impl Usage {
    pub fn new(history: Vec<UsageInterval>) -> Self {
        Self {
            history: Arc::new(history),
            current: None,
            pending: Vec::new(),
            last: None,
            observation: None,
            target: None,
            deadline: None,
            dirty: false,
        }
    }
    pub fn advance(&mut self, now: Stamp) {
        if self.last.is_some_and(|last| {
            now.monotonic_ms < last.monotonic_ms || now.monotonic_ms - last.monotonic_ms > 5000
        }) {
            self.close();
            self.observation = None;
        }
        if let Some(last) = self.last
            && let Some(elapsed) = now.monotonic_ms.checked_sub(last.monotonic_ms)
            && (1..=5000).contains(&elapsed)
            && let Some(activity) = self.observation.clone()
        {
            let attached = self
                .deadline
                .map_or(0, |end| end.saturating_sub(last.monotonic_ms).min(elapsed));
            if attached > 0 {
                self.append(
                    activity.clone(),
                    self.target.clone(),
                    last.unix_ms,
                    attached,
                );
            }
            if attached < elapsed {
                self.append(
                    activity,
                    None,
                    last.unix_ms + attached as i64,
                    elapsed - attached,
                );
            }
        }
        self.last = Some(now);
    }
    fn append(
        &mut self,
        activity: Activity,
        target: Option<FocusTarget>,
        start: i64,
        duration: u64,
    ) {
        if !self.current.as_ref().is_some_and(|row| {
            row.activity == activity
                && row.target == target
                && (row.started_at_ms + row.duration_ms as i64).abs_diff(start) <= 1000
        }) {
            self.close();
            self.current = Some(UsageInterval {
                id: uuid::Uuid::new_v4(),
                activity,
                target,
                started_at_ms: start,
                duration_ms: 0,
            });
        }
        self.current.as_mut().unwrap().duration_ms += duration;
        self.dirty = true;
    }
    pub fn context(&mut self, timer: &Timer) {
        let target = (timer.phase() == Phase::Running && timer.mode() == Mode::Focus)
            .then(|| timer.selected_target().cloned())
            .flatten();
        if self.target != target {
            self.close();
        }
        self.target = target;
        self.deadline = if self.target.is_some() {
            timer.running_deadline_ms()
        } else {
            None
        };
    }
    pub fn observe(&mut self, now: Stamp, activity: Option<Activity>) {
        self.advance(now);
        if self.observation != activity {
            self.close();
        }
        self.observation = activity;
    }
    fn close(&mut self) {
        if let Some(row) = self.current.take() {
            Arc::make_mut(&mut self.history).push(row.clone());
            self.pending.push(row);
        }
    }
    pub fn has_changes(&self) -> bool {
        self.dirty || !self.pending.is_empty()
    }
    pub fn writes(&self) -> Vec<UsageInterval> {
        self.pending
            .iter()
            .chain(self.current.iter())
            .cloned()
            .collect()
    }
    pub fn saved(&mut self) {
        self.pending.clear();
        self.dirty = false;
    }
}
