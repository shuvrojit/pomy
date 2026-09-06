//! Independent desktop capabilities and operating-system adapters.
mod wayland;
#[cfg(unix)]
pub use wayland::WaylandSource;
pub use wayland::{parse_hyprland, parse_sway};
mod environment;
pub use environment::{Backend, DesktopEnvironment};
mod monitor;
pub use monitor::*;
mod interruptions;
pub use interruptions::{DesktopEvent, InterruptionWatcher};
mod clock;
pub use clock::stamp;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod wayland_idle;
#[cfg(target_os = "linux")]
pub use linux::NativeSource;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::NativeSource;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{NativeSource, request_accessibility_permission};
