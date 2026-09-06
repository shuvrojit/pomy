use pomy_core::{Activity, Preferences};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Capability {
    Available,
    Limited(String),
    PermissionRequired(String),
    Unavailable(String),
    Error(String),
}

impl Default for Capability {
    fn default() -> Self {
        Self::Unavailable("Not detected".into())
    }
}

impl std::fmt::Display for Capability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Available => f.write_str("Available"),
            Self::Limited(reason) => write!(f, "Limited: {reason}"),
            Self::PermissionRequired(reason) => write!(f, "Permission required: {reason}"),
            Self::Unavailable(reason) => write!(f, "Unavailable: {reason}"),
            Self::Error(reason) => write!(f, "Error: {reason}"),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Capabilities {
    pub foreground: Capability,
    pub titles: Capability,
    pub idle: Capability,
    pub lock: Capability,
    pub sleep: Capability,
}

#[derive(Clone, Debug)]
pub struct PlatformSample {
    pub activity: Activity,
    pub locked: Option<bool>,
    pub capabilities: Capabilities,
}

pub trait DesktopSource {
    fn foreground(&mut self, include_titles: bool) -> Result<Activity, String>;
    fn idle_ms(&mut self) -> Option<u64>;
    fn locked(&mut self) -> Option<bool>;
    fn capabilities(&self) -> Capabilities;
}

pub struct Monitor<S> {
    source: S,
}

impl<S: DesktopSource> Monitor<S> {
    pub fn new(source: S) -> Self {
        Self { source }
    }
    pub fn poll(&mut self, preferences: &Preferences) -> PlatformSample {
        let locked = self.source.locked();
        let idle = self.source.idle_ms();
        let mut capabilities = self.source.capabilities();
        if idle.is_none() && capabilities.idle == Capability::Available {
            capabilities.idle = Capability::Unavailable("Idle query did not respond".into());
        }
        if locked.is_none() && capabilities.lock == Capability::Available {
            capabilities.lock = Capability::Unavailable("Screen lock query did not respond".into());
        }
        let activity = if !preferences.capture_activity || locked == Some(true) {
            Activity::Unknown(
                if locked == Some(true) {
                    "Screen is locked"
                } else {
                    "Tracking is off"
                }
                .into(),
            )
        } else if idle.is_some_and(|ms| ms >= u64::from(preferences.idle_minutes) * 60_000) {
            Activity::Idle
        } else {
            match self.source.foreground(preferences.capture_titles) {
                Ok(activity) => preferences.protect(activity),
                Err(reason) => {
                    capabilities.foreground = Capability::Error(reason.clone());
                    Activity::Unknown(reason)
                }
            }
        };
        PlatformSample {
            activity,
            locked,
            capabilities,
        }
    }
}
