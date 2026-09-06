use super::*;
use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use zbus::{
    blocking::{Connection, MessageIterator, Proxy, connection::Builder},
    zvariant::{OwnedObjectPath, OwnedValue},
};

pub(super) struct Watcher {
    connection: Option<Connection>,
    stopping: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Watcher {
    pub(super) fn new(callback: Callback, status: Status) -> Result<Self, String> {
        let connection = Builder::system()
            .map_err(|e| e.to_string())?
            .method_timeout(Duration::from_millis(500))
            .build()
            .map_err(|e| e.to_string())?;
        let manager = Proxy::new(
            &connection,
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
        )
        .map_err(|e| e.to_string())?;
        manager
            .get_property::<bool>("PreparingForSleep")
            .map_err(|e| e.to_string())?;
        let path: Option<OwnedObjectPath> =
            manager.call("GetSessionByPID", &(std::process::id(),)).ok();
        // Only subscribe to login-session metadata from the OS service.
        let rule = zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.login1")
            .map_err(|e| e.to_string())?
            .build();
        let messages = MessageIterator::for_match_rule(rule, &connection, Some(64))
            .map_err(|e| e.to_string())?;
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        let worker = std::thread::Builder::new()
            .name("pomy-logind-events".into())
            .spawn(move || {
                for message in messages {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(message) = message else {
                        break;
                    };
                    let header = message.header();
                    let member = header.member().map(|m| m.as_str()).unwrap_or("");
                    let object = header.path().map(|p| p.as_str()).unwrap_or("");
                    if member == "PrepareForSleep" && object == "/org/freedesktop/login1" {
                        callback(DesktopEvent::Pause(PauseReason::Sleeping));
                    } else if path.as_ref().is_some_and(|p| p.as_str() == object) {
                        match member {
                            "Lock" => callback(DesktopEvent::LockChanged(Some(true))),
                            "Unlock" => callback(DesktopEvent::LockChanged(Some(false))),
                            "PropertiesChanged" => {
                                if let Ok((interface, changed, _)) = message.body().deserialize::<(
                                    String,
                                    HashMap<String, OwnedValue>,
                                    Vec<String>,
                                )>(
                                ) && interface == "org.freedesktop.login1.Session"
                                {
                                    if let Some(locked) = changed
                                        .get("LockedHint")
                                        .and_then(|v| bool::try_from(v).ok())
                                    {
                                        callback(DesktopEvent::LockChanged(Some(locked)));
                                    }
                                    if changed.get("Active").and_then(|v| bool::try_from(v).ok())
                                        == Some(false)
                                    {
                                        callback(DesktopEvent::Pause(
                                            PauseReason::SystemInterruption,
                                        ));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                if !stop.load(Ordering::Relaxed) {
                    if let Ok(mut status) = status.lock() {
                        *status = fallback("logind disconnected");
                    }
                    callback(DesktopEvent::LockChanged(None));
                    callback(DesktopEvent::Pause(PauseReason::SystemInterruption));
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            connection: Some(connection),
            stopping,
            worker: Some(worker),
        })
    }
}
impl Drop for Watcher {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        if let Some(connection) = self.connection.take() {
            let _ = connection.close();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
