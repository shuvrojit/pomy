use super::*;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::sync::watch;

pub(super) fn start(
    trigger: String,
    status: SharedStatus,
    action: ActionSink,
    generation: Arc<AtomicU64>,
) -> watch::Sender<bool> {
    let (stop, mut stopped) = watch::channel(false);
    let version = generation.load(Ordering::Relaxed);
    let worker_status = status.clone();
    let worker = std::thread::Builder::new().name("pomy-shortcut-portal".into()).spawn(move || {
        let set = |capability| {
            if version == generation.load(Ordering::Relaxed) {
                if let Ok(mut status) = worker_status.lock() { status.shortcut = capability; }
                action(DesktopAction::StatusChanged);
            }
        };
        let result = (|| -> Result<(), String> {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
            runtime.block_on(async {
                let portal = tokio::time::timeout(Duration::from_secs(5), GlobalShortcuts::new()).await.map_err(|_| "Shortcut portal did not respond")?.map_err(|e| e.to_string())?;
                let session = tokio::select! { biased; _ = stopped.changed() => return Ok(()), result = portal.create_session(Default::default()) => result.map_err(|e| e.to_string())? };
                let result = async {
                let session_path = serde_json::to_value(&session).map_err(|e| e.to_string())?.as_str().ok_or("Invalid portal session handle")?.to_owned();
                let mut events = portal.receive_activated().await.map_err(|e| e.to_string())?;
                let mut closed = session.receive_closed().await.map_err(|e| e.to_string())?;
                let mut changes = portal.receive_shortcuts_changed().await.map_err(|e| e.to_string())?;
                let shortcuts = [NewShortcut::new("toggle", "Start or pause Pomy").preferred_trigger(trigger.as_str())];
                let binding = tokio::select! {
                    biased;
                    _ = stopped.changed() => return Ok(()),
                    result = portal.bind_shortcuts(&session, &shortcuts, None, Default::default()) => result.map_err(|e| e.to_string())?,
                };
                let bound = binding.response().map_err(|e| e.to_string())?;
                let shortcut = bound.shortcuts().iter().find(|s| s.id() == "toggle").ok_or("The desktop did not bind the shortcut")?;
                set(Capability::Limited(format!("Desktop binding: {}", shortcut.trigger_description())));
                let mut active = true;
                loop {
                    tokio::select! {
                        biased;
                        _ = stopped.changed() => return Ok(()),
                        _ = closed.next() => return Err("Desktop closed the shortcut session".into()),
                        change = changes.next() => {
                            let change = change.ok_or("Shortcut portal disconnected")?;
                            if change.session_handle().as_str() == session_path {
                                active = change.shortcuts().iter().any(|s| s.id() == "toggle");
                                if let Some(shortcut) = change.shortcuts().iter().find(|s| s.id() == "toggle") { set(Capability::Limited(format!("Desktop binding: {}", shortcut.trigger_description()))); }
                                else { set(Capability::Unavailable("Shortcut was removed by the desktop".into())); }
                            }
                        }
                        event = events.next() => {
                            let event = event.ok_or("Shortcut portal disconnected")?;
                            if active && event.session_handle().as_str() == session_path && event.shortcut_id() == "toggle" && version == generation.load(Ordering::Relaxed) { action(DesktopAction::Toggle); }
                        }
                    }
                }
                }.await;
                let _ = tokio::time::timeout(Duration::from_secs(2), session.close()).await;
                result
            })
        })();
        if let Err(error) = result { set(Capability::Unavailable(error)); }
    });
    if let Err(error) = worker
        && let Ok(mut state) = status.lock()
    {
        state.shortcut = Capability::Error(error.to_string());
    }
    stop
}
