//! Independent desktop capabilities and operating-system adapters.
mod wayland;
#[cfg(unix)]
pub use wayland::WaylandSource;
pub use wayland::{parse_hyprland, parse_sway};
mod environment;
pub use environment::{Backend, DesktopEnvironment};
mod monitor;
pub use monitor::*;
