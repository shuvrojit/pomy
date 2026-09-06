use crate::FocusTarget;
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActivityInterval {
    pub activity: Activity,
    pub target: Option<FocusTarget>,
    pub started_at_ms: i64,
    pub offset_ms: u64,
    pub duration_ms: u64,
}
