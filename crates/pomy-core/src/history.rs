use crate::{Activity, Allocation, Mode, Session, UsageInterval};
use uuid::Uuid;

/// Inclusive start and exclusive end, in UTC milliseconds. Filters operate on
/// recorded intervals, so crossing midnight or pausing never invents work time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryQuery {
    pub start_ms: i64,
    pub end_ms: i64,
    pub board_id: Option<Uuid>,
    pub task_id: Option<Uuid>,
    pub app: Option<String>,
}

impl Default for HistoryQuery {
    fn default() -> Self {
        Self {
            start_ms: i64::MIN,
            end_ms: i64::MAX,
            board_id: None,
            task_id: None,
            app: None,
        }
    }
}

impl HistoryQuery {
    pub fn select_usage(&self, intervals: &[UsageInterval]) -> Vec<UsageInterval> {
        intervals
            .iter()
            .filter_map(|interval| {
                if let Some(board_id) = self.board_id
                    && interval.target.as_ref().map(|target| target.board_id) != Some(board_id)
                {
                    return None;
                }
                if let Some(task_id) = self.task_id
                    && interval.target.as_ref().and_then(|target| target.task_id) != Some(task_id)
                {
                    return None;
                }
                if let Some(app) = &self.app
                    && !matches!(&interval.activity, Activity::App { name, .. } if name == app)
                {
                    return None;
                }
                let end = interval
                    .started_at_ms
                    .checked_add(i64::try_from(interval.duration_ms).ok()?)?;
                let start = interval.started_at_ms.max(self.start_ms);
                let stop = end.min(self.end_ms);
                if start >= stop {
                    return None;
                }
                let mut clipped = interval.clone();
                clipped.started_at_ms = start;
                clipped.duration_ms = (stop - start) as u64;
                Some(clipped)
            })
            .collect()
    }

    pub fn select(&self, sessions: &[Session]) -> Vec<Session> {
        sessions.iter().filter(|s| s.mode == Mode::Focus).filter_map(|session| {
            let mut selected = session.clone();
            selected.duration_ms = 0;
            selected.allocations.clear();
            selected.activities.clear();
            for allocation in &session.allocations {
                if self.board_id.is_some() && self.board_id != allocation.target.as_ref().map(|t| t.board_id) { continue; }
                if self.task_id.is_some() && self.task_id != allocation.target.as_ref().and_then(|t| t.task_id) { continue; }
                let start = allocation.started_at_ms.max(self.start_ms);
                let end = allocation.started_at_ms.saturating_add(allocation.duration_ms.min(i64::MAX as u64) as i64).min(self.end_ms);
                if start >= end { continue; }
                let offset = allocation.offset_ms + (start - allocation.started_at_ms) as u64;
                let last = offset + (end - start) as u64;
                if let Some(app) = &self.app {
                    for activity in &session.activities {
                        if !matches!(&activity.activity, Activity::App { name, .. } if name == app) { continue; }
                        let begin = offset.max(activity.offset_ms);
                        let stop = last.min(activity.offset_ms + activity.duration_ms);
                        if begin < stop { append(&mut selected, session, allocation, begin, stop); }
                    }
                } else {
                    append(&mut selected, session, allocation, offset, last);
                }
            }
            if selected.duration_ms == 0 { None } else {
                selected.started_at_ms = selected.allocations.first().unwrap().started_at_ms;
                selected.ended_at_ms = selected.allocations.last().map(|a| a.started_at_ms.saturating_add(a.duration_ms as i64));
                Some(selected)
            }
        }).collect()
    }
}

fn append(
    selected: &mut Session,
    original: &Session,
    allocation: &Allocation,
    start: u64,
    end: u64,
) {
    let mut piece = allocation.clone();
    piece.started_at_ms = allocation
        .started_at_ms
        .saturating_add((start - allocation.offset_ms) as i64);
    piece.offset_ms = selected.duration_ms;
    piece.duration_ms = end - start;
    for activity in &original.activities {
        let begin = start.max(activity.offset_ms);
        let stop = end.min(activity.offset_ms + activity.duration_ms);
        if begin < stop {
            let mut part = activity.clone();
            part.started_at_ms = activity
                .started_at_ms
                .saturating_add((begin - activity.offset_ms) as i64);
            part.offset_ms = selected.duration_ms + begin - start;
            part.duration_ms = stop - begin;
            selected.activities.push(part);
        }
    }
    selected.allocations.push(piece);
    selected.duration_ms += end - start;
}
