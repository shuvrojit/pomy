use crate::Capability;
use pomy_core::PauseReason;
use std::sync::{Arc, Mutex};

#[cfg(target_os = "linux")]
#[path = "interruptions/linux.rs"]
mod native;
#[cfg(target_os = "windows")]
#[path = "interruptions/windows.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "interruptions/macos.rs"]
mod native;

#[derive(Clone, Copy, Debug)]
pub enum DesktopEvent {
    Pause(PauseReason),
    LockChanged(Option<bool>),
}
type Callback = Arc<dyn Fn(DesktopEvent) + Send + Sync>;
type Status = Arc<Mutex<Capability>>;

pub struct InterruptionWatcher {
    _native: Option<native::Watcher>,
    status: Status,
}
impl InterruptionWatcher {
    pub fn start(callback: Callback) -> Self {
        let status = Arc::new(Mutex::new(Capability::Available));
        let native = match native::Watcher::new(callback, status.clone()) {
            Ok(watcher) => Some(watcher),
            Err(error) => {
                if let Ok(mut status) = status.lock() {
                    *status = fallback(&error);
                }
                None
            }
        };
        Self {
            _native: native,
            status,
        }
    }
    pub fn capability(&self) -> Capability {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| fallback("Event monitor unavailable"))
    }
}
fn fallback(reason: &str) -> Capability {
    Capability::Limited(format!("System-clock sleep detection only: {reason}"))
}
