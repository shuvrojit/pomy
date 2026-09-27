use crate::{Command, Snapshot};
use pomy_core::{Phase, Preferences};
use pomy_platform::Capability;
use std::sync::{Arc, Mutex, mpsc};
mod autostart;
mod shortcuts;
mod timer_icon;
pub use shortcuts::portal_shortcut_trigger;
pub use timer_icon::tray_icon_rgba;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "linux")]
pub use autostart::install_login_entry;

#[cfg(target_os = "linux")]
#[path = "desktop/tray_linux.rs"]
mod native_tray;
#[cfg(any(target_os = "windows", target_os = "macos"))]
#[path = "desktop/tray_native.rs"]
mod native_tray;

#[derive(Clone, Copy, Debug)]
pub enum DesktopAction {
    Show,
    ToggleWindow,
    Toggle,
    Finish,
    Settings,
    QuickNote,
    Quit,
    TrayLost,
    StatusChanged,
}
impl DesktopAction {
    pub fn command(self) -> Option<Command> {
        match self {
            Self::Toggle => Some(Command::Toggle),
            Self::Finish => Some(Command::Finish),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DesktopStatus {
    pub tray: Capability,
    pub shortcut: Capability,
    pub autostart: Capability,
}
impl DesktopStatus {
    pub fn can_hide_window(&self, preferences: &Preferences) -> bool {
        preferences.close_to_tray
    }
}

type SharedStatus = Arc<Mutex<DesktopStatus>>;
type ActionSink = Arc<dyn Fn(DesktopAction) + Send + Sync>;
#[derive(Clone)]
struct TrayModel {
    title: String,
    toggle: &'static str,
    can_finish: bool,
    icon: Vec<u8>,
}

pub struct DesktopControls {
    tray: native_tray::NativeTray,
    events: mpsc::Receiver<DesktopAction>,
    status: SharedStatus,
    last_title: String,
    login: mpsc::Sender<bool>,
    applied_login: Option<bool>,
    shortcuts: shortcuts::Shortcuts,
}

impl DesktopControls {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>, directory: std::path::PathBuf) -> Self {
        let status = Arc::new(Mutex::new(DesktopStatus::default()));
        let (sender, events) = mpsc::channel();
        let action: ActionSink = Arc::new(move |event| {
            let _ = sender.send(event);
            wake();
        });
        let login = autostart::worker(directory, status.clone(), action.clone());
        let shortcuts = shortcuts::Shortcuts::new(status.clone(), action.clone());
        let tray = native_tray::NativeTray::new(action, status.clone());
        Self {
            tray,
            events,
            status,
            last_title: String::new(),
            login,
            applied_login: None,
            shortcuts,
        }
    }
    pub fn status(&self) -> DesktopStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn poll(&mut self) -> Vec<DesktopAction> {
        self.events.try_iter().collect()
    }
    pub fn update(&mut self, snapshot: &Snapshot) {
        self.shortcuts
            .update(&snapshot.state.preferences.global_shortcut);
        let enabled = snapshot.state.preferences.launch_at_login;
        if self.applied_login != Some(enabled) {
            if self.applied_login.is_some() || enabled {
                if self.login.send(enabled).is_err()
                    && let Ok(mut status) = self.status.lock()
                {
                    status.autostart = Capability::Error("Login settings service stopped".into());
                }
            } else if let Ok(mut status) = self.status.lock() {
                status.autostart = Capability::Unavailable("Disabled".into());
            }
            self.applied_login = Some(enabled);
        }
        let timer = &snapshot.state.timer;
        let seconds = timer.remaining_ms().div_ceil(1000);
        let title = format!(
            "Pomy · {:?} {:02}:{:02} · {:?}",
            timer.mode(),
            seconds / 60,
            seconds % 60,
            timer.phase()
        );
        if title != self.last_title {
            let accepted = self.tray.update(TrayModel {
                title: title.clone(),
                toggle: if timer.phase() == Phase::Running {
                    "Pause"
                } else {
                    "Start / resume"
                },
                can_finish: matches!(timer.phase(), Phase::Running | Phase::Paused),
                icon: tray_icon_rgba(timer, 32),
            });
            if accepted {
                self.last_title = title;
            }
        }
    }
}

/// A small clock drawn into our own icon buffer. No external image or process data.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let px = x as f32 / size as f32 - 0.5;
            let py = y as f32 / size as f32 - 0.5;
            let radius = (px * px + py * py).sqrt();
            let hand = (px.abs() < 0.035 && (-0.25..=0.04).contains(&py))
                || (py.abs() < 0.035 && (0.0..=0.22).contains(&px));
            let pixel = if radius > 0.47 {
                [0, 0, 0, 0]
            } else if hand || (0.33..0.38).contains(&radius) {
                [255, 249, 238, 255]
            } else {
                [190, 76, 49, 255]
            };
            rgba.extend(pixel);
        }
    }
    rgba
}
