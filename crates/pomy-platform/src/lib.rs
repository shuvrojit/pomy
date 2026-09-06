//! Independent desktop capabilities and operating-system adapters.
mod wayland;
pub use wayland::{parse_hyprland, parse_sway};
mod environment;
pub use environment::{Backend, DesktopEnvironment};
