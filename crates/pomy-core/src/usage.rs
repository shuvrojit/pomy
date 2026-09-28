use crate::{Activity, FocusTarget, HistoryQuery};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Labels belong to an application, including its past and future usage.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationLabels {
    pub class: Option<String>,
    pub tags: Vec<String>,
}

impl ApplicationLabels {
    pub fn new(class: &str, tags: Vec<String>) -> Result<Self, String> {
        let class = class.trim();
        let mut unique = std::collections::BTreeMap::new();
        for tag in tags {
            let tag = tag.trim();
            if !tag.is_empty() {
                unique
                    .entry(tag.to_lowercase())
                    .or_insert_with(|| tag.to_owned());
            }
        }
        let labels = Self {
            class: (!class.is_empty()).then(|| class.to_owned()),
            tags: unique.into_values().collect(),
        };
        labels.validate()?;
        Ok(labels)
    }

    pub fn validate(&self) -> Result<(), String> {
        let valid_name = |name: &str, max: usize| {
            !name.is_empty()
                && name == name.trim()
                && name.chars().count() <= max
                && !name.chars().any(char::is_control)
        };
        if self
            .class
            .as_ref()
            .is_some_and(|name| !valid_name(name, 80))
        {
            return Err("Class names must contain 1–80 characters without line breaks.".into());
        }
        if self.tags.len() > 20 {
            return Err("Use at most 20 tags per application.".into());
        }
        let mut unique = std::collections::BTreeSet::new();
        for tag in &self.tags {
            if !valid_name(tag, 40) || tag.contains(',') {
                return Err(
                    "Tags must contain 1–40 characters without commas or line breaks.".into(),
                );
            }
            if !unique.insert(tag.to_lowercase()) {
                return Err("Application tags must be unique.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ActivityLabelFilter {
    #[default]
    All,
    Unlabelled,
    Named(String),
}

impl ActivityLabelFilter {
    fn matches<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> bool {
        let mut names = names.into_iter();
        match self {
            Self::All => true,
            Self::Unlabelled => names.next().is_none(),
            Self::Named(expected) => {
                names.any(|name| name.to_lowercase() == expected.to_lowercase())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UsageAssignment {
    #[default]
    All,
    Assigned,
    Unassigned,
}

/// An application-only view. Labels are resolved at query time so changes apply
/// to all recorded usage without rewriting intervals or changing focus totals.
#[derive(Clone, Debug, Default)]
pub struct UsageQuery {
    pub history: HistoryQuery,
    pub search: String,
    pub class: ActivityLabelFilter,
    pub tag: ActivityLabelFilter,
    pub assignment: UsageAssignment,
}

impl UsageQuery {
    pub fn select(
        &self,
        intervals: &[UsageInterval],
        labels: &BTreeMap<String, ApplicationLabels>,
    ) -> Vec<UsageInterval> {
        let search = self.search.trim().to_lowercase();
        self.history
            .select_usage(intervals)
            .into_iter()
            .filter(|row| {
                let Activity::App { name, title } = &row.activity else {
                    return false;
                };
                let assigned = row
                    .target
                    .as_ref()
                    .and_then(|target| target.task_id)
                    .is_some();
                let assignment_matches = match self.assignment {
                    UsageAssignment::All => true,
                    UsageAssignment::Assigned => assigned,
                    UsageAssignment::Unassigned => !assigned,
                };
                let metadata = labels.get(name);
                assignment_matches
                    && self
                        .class
                        .matches(metadata.and_then(|labels| labels.class.as_deref()))
                    && self.tag.matches(
                        metadata
                            .into_iter()
                            .flat_map(|labels| labels.tags.iter().map(String::as_str)),
                    )
                    && (search.is_empty()
                        || name.to_lowercase().contains(&search)
                        || title
                            .as_ref()
                            .is_some_and(|title| title.to_lowercase().contains(&search)))
            })
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageInterval {
    pub id: Uuid,
    pub activity: Activity,
    pub target: Option<FocusTarget>,
    pub started_at_ms: i64,
    pub duration_ms: u64,
}

impl crate::AppState {
    pub fn validate_usage(&self, usage: &UsageInterval) -> Result<(), String> {
        if usage.id.is_nil() {
            return Err("Usage interval ID cannot be nil".into());
        }
        let duration = i64::try_from(usage.duration_ms).map_err(|_| "Usage duration overflow")?;
        chrono::DateTime::from_timestamp_millis(usage.started_at_ms)
            .ok_or("Usage timestamp is outside the supported calendar range")?;
        let end = usage
            .started_at_ms
            .checked_add(duration)
            .ok_or("Usage timestamp overflow")?;
        chrono::DateTime::from_timestamp_millis(end)
            .ok_or("Usage timestamp is outside the supported calendar range")?;
        if usage.duration_ms == 0 {
            return Err("Usage duration must be positive".into());
        }
        if let Some(target) = &usage.target {
            self.validate_target(target)?;
        }
        Ok(())
    }
}
