use crate::{Backend, Capabilities, Capability, DesktopEnvironment, DesktopSource, WaylandSource};
use pomy_core::Activity;
use std::time::Duration;
use x11rb::{
    connection::Connection as _,
    protocol::{
        screensaver::ConnectionExt as _,
        xproto::{AtomEnum, ConnectionExt as _},
    },
    rust_connection::RustConnection,
};
use zbus::blocking::{Connection, Proxy, connection::Builder};

pub struct NativeSource {
    backend: Backend,
    wayland: WaylandSource,
    x11: Option<(RustConnection, u32)>,
    system_bus: Option<Connection>,
    session_bus: Option<Connection>,
    session_path: Option<zbus::zvariant::OwnedObjectPath>,
    capabilities: Capabilities,
    native_idle: Option<crate::wayland_idle::IdleMonitor>,
}

impl Default for NativeSource {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeSource {
    pub fn new() -> Self {
        let environment = DesktopEnvironment::detect();
        let native_idle = environment
            .wayland
            .then(crate::wayland_idle::IdleMonitor::start);
        let backend = environment.backend();
        let x11 = if backend == Backend::X11 {
            x11rb::connect(environment.display.as_deref())
                .ok()
                .map(|(connection, screen)| {
                    let root = connection.setup().roots[screen].root;
                    (connection, root)
                })
        } else {
            None
        };
        let system_bus = Builder::system()
            .ok()
            .and_then(|b| b.method_timeout(Duration::from_millis(500)).build().ok());
        let session_bus = Builder::session()
            .ok()
            .and_then(|b| b.method_timeout(Duration::from_millis(500)).build().ok());
        let session_path = system_bus.as_ref().and_then(|connection| {
            Proxy::new(
                connection,
                "org.freedesktop.login1",
                "/org/freedesktop/login1",
                "org.freedesktop.login1.Manager",
            )
            .ok()?
            .call("GetSessionByPID", &(std::process::id(),))
            .ok()
        });
        let foreground = match backend {
            Backend::Unavailable => Capability::Unavailable(
                "This Wayland desktop has no supported native capture API".into(),
            ),
            Backend::X11 if x11.is_none() => {
                Capability::Unavailable("X11 display connection failed".into())
            }
            _ => Capability::Available,
        };
        let lock = if session_path.is_some() {
            Capability::Limited("Requires the screen locker to report its state to logind".into())
        } else {
            Capability::Unavailable("Session lock state is not exposed".into())
        };
        let capabilities = Capabilities {
            titles: foreground.clone(),
            foreground,
            lock,
            sleep: Capability::Limited(
                "Suspend-inclusive heartbeat; logind signals when available".into(),
            ),
            ..Default::default()
        };
        Self {
            backend,
            wayland: WaylandSource::new(environment),
            x11,
            system_bus,
            session_bus,
            session_path,
            capabilities,
            native_idle,
        }
    }
    fn x11_foreground(&self, include_titles: bool) -> Result<Activity, String> {
        let (connection, root) = self.x11.as_ref().ok_or("X11 display is unavailable")?;
        let atom = |name: &[u8]| -> Result<u32, String> {
            connection
                .intern_atom(false, name)
                .map_err(|_| "X11 request failed")?
                .reply()
                .map(|r| r.atom)
                .map_err(|_| "X11 reply failed".into())
        };
        let active = connection
            .get_property(
                false,
                *root,
                atom(b"_NET_ACTIVE_WINDOW")?,
                AtomEnum::WINDOW,
                0,
                1,
            )
            .map_err(|_| "X11 request failed")?
            .reply()
            .map_err(|_| "X11 reply failed")?;
        let Some(window) = active
            .value32()
            .and_then(|mut values| values.next())
            .filter(|id| *id != 0)
        else {
            return Ok(Activity::Unknown("No focused application".into()));
        };
        let property = |property: u32| -> Result<Vec<u8>, String> {
            Ok(connection
                .get_property(false, window, property, AtomEnum::ANY, 0, 4096)
                .map_err(|_| "X11 request failed")?
                .reply()
                .map_err(|_| "X11 reply failed")?
                .value)
        };
        let class = property(AtomEnum::WM_CLASS.into())?;
        let name = class
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .next_back()
            .map(|s| String::from_utf8_lossy(s).into_owned())
            .unwrap_or_else(|| "Unknown application".into());
        let title = if include_titles {
            let mut bytes = property(atom(b"_NET_WM_NAME")?)?;
            if bytes.is_empty() {
                bytes = property(AtomEnum::WM_NAME.into())?;
            }
            (!bytes.is_empty()).then(|| String::from_utf8_lossy(&bytes).into_owned())
        } else {
            None
        };
        Ok(Activity::App { name, title })
    }
}

impl DesktopSource for NativeSource {
    fn foreground(&mut self, include_titles: bool) -> Result<Activity, String> {
        match self.backend {
            Backend::X11 => self.x11_foreground(include_titles),
            Backend::Hyprland | Backend::Sway => {
                self.wayland.sample().map(|activity| match activity {
                    Activity::App { name, title } => Activity::App {
                        name,
                        title: if include_titles { title } else { None },
                    },
                    other => other,
                })
            }
            Backend::Unavailable => Ok(Activity::Unknown(
                "Foreground capture is unavailable on this desktop".into(),
            )),
        }
    }
    fn idle_ms(&mut self) -> Option<u64> {
        let idle = if let Some(idle) = self
            .native_idle
            .as_ref()
            .and_then(|monitor| monitor.idle_ms())
        {
            Some(idle)
        } else if let Some((connection, root)) = &self.x11 {
            connection
                .screensaver_query_info(*root)
                .ok()
                .and_then(|request| request.reply().ok())
                .map(|r| u64::from(r.ms_since_user_input))
        } else {
            self.session_bus.as_ref().and_then(|connection| {
                Proxy::new(
                    connection,
                    "org.gnome.Mutter.IdleMonitor",
                    "/org/gnome/Mutter/IdleMonitor/Core",
                    "org.gnome.Mutter.IdleMonitor",
                )
                .ok()?
                .call::<_, _, u64>("GetIdletime", &())
                .ok()
            })
        };
        self.capabilities.idle = if idle.is_some() {
            Capability::Available
        } else {
            Capability::Unavailable("No supported idle monitor responded".into())
        };
        idle
    }
    fn locked(&mut self) -> Option<bool> {
        let connection = self.system_bus.as_ref()?;
        let path = self.session_path.as_ref()?;
        let result = Proxy::new(
            connection,
            "org.freedesktop.login1",
            path.as_str(),
            "org.freedesktop.login1.Session",
        )
        .ok()?
        .get_property("LockedHint")
        .ok();
        if result.is_none() {
            self.capabilities.lock =
                Capability::Unavailable("Session lock monitor is disconnected".into());
        }
        result
    }
    fn capabilities(&self) -> Capabilities {
        self.capabilities.clone()
    }
}
