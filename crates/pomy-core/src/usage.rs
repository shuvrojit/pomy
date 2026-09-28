use crate::{Activity, FocusTarget};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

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
