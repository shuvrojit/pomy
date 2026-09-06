use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    X11,
    Hyprland,
    Sway,
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct DesktopEnvironment {
    pub wayland: bool,
    pub display: Option<String>,
    pub hyprland_socket: Option<PathBuf>,
    pub sway_socket: Option<PathBuf>,
}

impl DesktopEnvironment {
    pub fn detect() -> Self {
        let hyprland_socket = std::env::var_os("XDG_RUNTIME_DIR")
            .zip(std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE"))
            .map(|(runtime, signature)| {
                PathBuf::from(runtime)
                    .join("hypr")
                    .join(signature)
                    .join(".socket.sock")
            });
        Self {
            wayland: std::env::var_os("WAYLAND_DISPLAY").is_some()
                || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland"),
            display: std::env::var("DISPLAY").ok(),
            hyprland_socket,
            sway_socket: std::env::var_os("SWAYSOCK").map(PathBuf::from),
        }
    }
    pub fn backend(&self) -> Backend {
        if self.wayland {
            if self.hyprland_socket.is_some() {
                Backend::Hyprland
            } else if self.sway_socket.is_some() {
                Backend::Sway
            } else {
                Backend::Unavailable
            }
        } else if self.display.is_some() {
            Backend::X11
        } else {
            Backend::Unavailable
        }
    }
}
