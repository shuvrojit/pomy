use crate::FocusTarget;
use crate::{Mode, Session};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    App { name: String, title: Option<String> },
    Idle,
    Unknown(String),
}

impl Default for Activity {
    fn default() -> Self {
        Self::Unknown("Tracking is off".into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityInterval {
    pub activity: Activity,
    pub target: Option<FocusTarget>,
    pub started_at_ms: i64,
    pub offset_ms: u64,
    pub duration_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistractionRule {
    pub board_id: Option<Uuid>,
    pub app_pattern: String,
    pub title_pattern: String,
}

impl DistractionRule {
    pub fn new(board_id: Option<Uuid>, app: &str, title: &str) -> Result<Self, String> {
        let rule = Self {
            board_id,
            app_pattern: app.into(),
            title_pattern: title.into(),
        };
        rule.validate()?;
        Ok(rule)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.app_pattern.is_empty() && self.title_pattern.is_empty() {
            return Err("Enter an application or title pattern".into());
        }
        compile_pattern(&self.app_pattern)?;
        compile_pattern(&self.title_pattern)?;
        Ok(())
    }
}

fn compile_pattern(pattern: &str) -> Result<Option<Regex>, String> {
    if pattern.is_empty() {
        return Ok(None);
    }
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .map(Some)
        .map_err(|e| e.to_string())
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub focus_ms: u64,
    pub non_distracting_ms: u64,
    pub distracting_ms: u64,
    pub idle_ms: u64,
    pub unknown_ms: u64,
}

impl Report {
    pub fn from_sessions(sessions: &[Session], rules: &[DistractionRule]) -> Self {
        let compiled: Vec<_> = rules
            .iter()
            .filter_map(|r| {
                Some((
                    r.board_id,
                    compile_pattern(&r.app_pattern).ok()?,
                    compile_pattern(&r.title_pattern).ok()?,
                ))
            })
            .collect();
        let mut report = Self::default();
        for session in sessions.iter().filter(|s| s.mode == Mode::Focus) {
            report.focus_ms += session.duration_ms;
            let mut covered = 0;
            for interval in &session.activities {
                let duration = interval.duration_ms;
                covered += duration;
                match &interval.activity {
                    Activity::Idle => report.idle_ms += duration,
                    Activity::Unknown(_) => report.unknown_ms += duration,
                    Activity::App { name, title } => {
                        let mut unknown = false;
                        let mut distracting = false;
                        for (board, app_re, title_re) in &compiled {
                            if board.is_some()
                                && *board != interval.target.as_ref().map(|t| t.board_id)
                            {
                                continue;
                            }
                            if app_re.as_ref().is_some_and(|re| !re.is_match(name)) {
                                continue;
                            }
                            if let Some(re) = title_re {
                                let Some(title) = title else {
                                    unknown = true;
                                    continue;
                                };
                                if !re.is_match(title) {
                                    continue;
                                }
                            }
                            distracting = true;
                            break;
                        }
                        if distracting {
                            report.distracting_ms += duration;
                        } else if unknown {
                            report.unknown_ms += duration;
                        } else {
                            report.non_distracting_ms += duration;
                        }
                    }
                }
            }
            report.unknown_ms += session.duration_ms.saturating_sub(covered);
        }
        report
    }
    pub fn focus_percent(&self) -> Option<f64> {
        let active = self.non_distracting_ms + self.distracting_ms;
        (active > 0).then(|| self.non_distracting_ms as f64 * 100.0 / active as f64)
    }
    pub fn coverage_percent(&self) -> Option<f64> {
        (self.focus_ms > 0).then(|| {
            (self.focus_ms.saturating_sub(self.unknown_ms)) as f64 * 100.0 / self.focus_ms as f64
        })
    }
}
