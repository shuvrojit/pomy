use super::{Period, charts, midnight, session_apps};
use crate::Snapshot;
use chrono::{Datelike, NaiveDate};
use pomy_core::{DistractionRule, HistoryQuery, Report, Session};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use uuid::Uuid;

/// Retain the source Arc as well as its identity: an allocator cannot reuse a
/// dropped history's address and accidentally make a replacement look current.
#[derive(Default)]
pub(super) struct Cache {
    history: Option<Arc<Vec<Session>>>,
    apps: Arc<BTreeSet<String>>,
    data: Option<Arc<Data>>,
}

pub(super) struct Data {
    query: HistoryQuery,
    date: NaiveDate,
    period: Period,
    rules: Vec<DistractionRule>,
    pub sessions: Vec<Session>,
    pub report: Report,
    pub trend: Vec<charts::Bucket>,
    pub calendar: BTreeMap<NaiveDate, u64>,
    pub task_totals: BTreeMap<Uuid, u64>,
}

impl Cache {
    pub fn apps(&mut self, snapshot: &Snapshot) -> Arc<BTreeSet<String>> {
        if !self
            .history
            .as_ref()
            .is_some_and(|history| Arc::ptr_eq(history, &snapshot.history))
        {
            self.history = Some(snapshot.history.clone());
            self.apps = Arc::new(session_apps(snapshot));
            self.data = None;
        }
        self.apps.clone()
    }

    pub fn data(
        &mut self,
        snapshot: &Snapshot,
        query: &HistoryQuery,
        date: NaiveDate,
        period: Period,
        dates: (NaiveDate, NaiveDate),
    ) -> Arc<Data> {
        let rules = &snapshot.state.preferences.distraction_rules;
        if !self.data.as_ref().is_some_and(|data| {
            data.query == *query
                && data.date == date
                && data.period == period
                && data.rules == *rules
        }) {
            let sessions = query.select(&snapshot.history);
            let report = Report::from_sessions(&sessions, rules);
            let trend = charts::buckets(&sessions, query, period, dates.0, dates.1);
            let mut task_totals = BTreeMap::new();
            for allocation in sessions.iter().flat_map(|session| &session.allocations) {
                if let Some(task) = allocation.target.as_ref().and_then(|target| target.task_id) {
                    *task_totals.entry(task).or_default() += allocation.duration_ms;
                }
            }
            // Calendar totals cover the whole displayed month, independently of
            // the period selected above. Reuse interval clipping and app filters.
            let mut calendar = BTreeMap::new();
            let mut day = date.with_day(1).unwrap();
            let end = day.checked_add_months(chrono::Months::new(1)).unwrap();
            while day < end {
                let total = HistoryQuery {
                    start_ms: midnight(day),
                    end_ms: midnight(day.succ_opt().unwrap()),
                    ..query.clone()
                }
                .select(&snapshot.history)
                .iter()
                .map(|session| session.duration_ms)
                .sum();
                calendar.insert(day, total);
                day = day.succ_opt().unwrap();
            }
            self.data = Some(Arc::new(Data {
                query: query.clone(),
                date,
                period,
                rules: rules.clone(),
                sessions,
                report,
                trend,
                calendar,
                task_totals,
            }));
        }
        self.data.as_ref().unwrap().clone()
    }
}
