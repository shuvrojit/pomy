use pomy_core::Activity;
use serde_json::Value;

pub fn parse_hyprland(json: &str) -> Result<Activity, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "Invalid Hyprland response")?;
    Ok(application(
        value.get("class").and_then(Value::as_str),
        value.get("title").and_then(Value::as_str),
    ))
}

pub fn parse_sway(json: &str) -> Result<Activity, String> {
    let value: Value = serde_json::from_str(json).map_err(|_| "Invalid Sway response")?;
    Ok(focused(&value).unwrap_or_else(|| Activity::Unknown("No focused application".into())))
}

fn application(name: Option<&str>, title: Option<&str>) -> Activity {
    match name.filter(|name| !name.is_empty()) {
        Some(name) => Activity::App {
            name: name.into(),
            title: title.filter(|s| !s.is_empty()).map(str::to_owned),
        },
        None => Activity::Unknown("No focused application".into()),
    }
}

fn focused(node: &Value) -> Option<Activity> {
    let app = node
        .get("app_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| node.get("window_properties")?.get("class")?.as_str());
    if node.get("focused").and_then(Value::as_bool) == Some(true) && app.is_some() {
        return Some(application(app, node.get("name").and_then(Value::as_str)));
    }
    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = node.get(key).and_then(Value::as_array) {
            for child in children {
                if let Some(activity) = focused(child) {
                    return Some(activity);
                }
            }
        }
    }
    None
}

#[cfg(unix)]
pub struct WaylandSource {
    environment: crate::DesktopEnvironment,
}

#[cfg(unix)]
impl WaylandSource {
    pub fn new(environment: crate::DesktopEnvironment) -> Self {
        Self { environment }
    }
    pub fn sample(&mut self) -> Result<Activity, String> {
        use crate::Backend;
        use std::{
            io::{Read, Write},
            os::unix::net::UnixStream,
            time::Duration,
        };
        let backend = self.environment.backend();
        let path = match backend {
            Backend::Hyprland => self.environment.hyprland_socket.as_ref(),
            Backend::Sway => self.environment.sway_socket.as_ref(),
            _ => None,
        }
        .ok_or("Foreground capture is unavailable on this Wayland desktop")?;
        let mut stream =
            UnixStream::connect(path).map_err(|_| "Compositor connection is unavailable")?;
        stream
            .set_read_timeout(Some(Duration::from_millis(500)))
            .map_err(|_| "Cannot set IPC timeout")?;
        stream
            .set_write_timeout(Some(Duration::from_millis(500)))
            .map_err(|_| "Cannot set IPC timeout")?;
        let mut payload = Vec::new();
        match backend {
            Backend::Hyprland => {
                stream
                    .write_all(b"j/activewindow")
                    .map_err(|_| "Compositor request failed")?;
                (&mut stream)
                    .take(8 * 1024 * 1024)
                    .read_to_end(&mut payload)
                    .map_err(|_| "Compositor response timed out")?;
                parse_hyprland(
                    std::str::from_utf8(&payload).map_err(|_| "Invalid response encoding")?,
                )
            }
            Backend::Sway => {
                stream
                    .write_all(b"i3-ipc\0\0\0\0\x04\0\0\0")
                    .map_err(|_| "Compositor request failed")?;
                let mut header = [0_u8; 14];
                stream
                    .read_exact(&mut header)
                    .map_err(|_| "Compositor response is incomplete")?;
                if &header[..6] != b"i3-ipc" || header[10..] != 4_u32.to_le_bytes() {
                    return Err("Invalid Sway response header".into());
                }
                let size =
                    u32::from_le_bytes(header[6..10].try_into().map_err(|_| "Invalid length")?)
                        as usize;
                if size > 8 * 1024 * 1024 {
                    return Err("Compositor response exceeds the size limit".into());
                }
                payload.resize(size, 0);
                stream
                    .read_exact(&mut payload)
                    .map_err(|_| "Compositor response is incomplete")?;
                parse_sway(std::str::from_utf8(&payload).map_err(|_| "Invalid response encoding")?)
            }
            _ => Err("Unsupported compositor".into()),
        }
    }
}
