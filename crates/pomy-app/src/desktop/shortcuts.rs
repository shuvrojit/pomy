use super::*;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{HotKey, Modifiers},
};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) struct Shortcuts {
    native: Option<(GlobalHotKeyManager, HotKey)>,
    active_id: Arc<AtomicU64>,
    status: SharedStatus,
    #[cfg(target_os = "linux")]
    action: ActionSink,
    applied: Option<Option<String>>,
    #[cfg(target_os = "linux")]
    portal: Option<tokio::sync::watch::Sender<bool>>,
    #[cfg(target_os = "linux")]
    generation: Arc<AtomicU64>,
}

impl Shortcuts {
    pub(super) fn new(status: SharedStatus, action: ActionSink) -> Self {
        let active_id = Arc::new(AtomicU64::new(0));
        let active = active_id.clone();
        let callback = action.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed
                && active.load(Ordering::Relaxed) == u64::from(event.id) + 1
            {
                callback(DesktopAction::Toggle);
            }
        }));
        Self {
            native: None,
            active_id,
            status,
            #[cfg(target_os = "linux")]
            action,
            applied: None,
            #[cfg(target_os = "linux")]
            portal: None,
            #[cfg(target_os = "linux")]
            generation: Arc::new(AtomicU64::new(0)),
        }
    }
    pub(super) fn update(&mut self, desired: &Option<String>) {
        if self.applied.as_ref() == Some(desired) {
            return;
        }
        self.applied = Some(desired.clone());
        self.active_id.store(0, Ordering::Relaxed);
        if let Some((manager, key)) = self.native.take() {
            let _ = manager.unregister(key);
        }
        #[cfg(target_os = "linux")]
        {
            self.generation.fetch_add(1, Ordering::Relaxed);
            if let Some(stop) = self.portal.take() {
                let _ = stop.send(true);
            }
        }
        let Some(desired) = desired else {
            self.set(Capability::Unavailable("Disabled".into()));
            return;
        };
        let key = match desired.parse::<HotKey>() {
            Ok(key) => key,
            Err(error) => {
                self.set(Capability::Error(error.to_string()));
                return;
            }
        };
        #[cfg(target_os = "linux")]
        if pomy_platform::DesktopEnvironment::detect().wayland {
            let trigger = match portal_shortcut_trigger(desired) {
                Ok(trigger) => trigger,
                Err(error) => {
                    self.set(Capability::Error(error));
                    return;
                }
            };
            self.set(Capability::PermissionRequired(
                "Waiting for the desktop shortcut portal".into(),
            ));
            self.portal = Some(super::portal::start(
                trigger,
                self.status.clone(),
                self.action.clone(),
                self.generation.clone(),
            ));
            return;
        }
        match GlobalHotKeyManager::new().and_then(|manager| {
            manager.register(key)?;
            Ok(manager)
        }) {
            Ok(manager) => {
                self.active_id
                    .store(u64::from(key.id()) + 1, Ordering::Relaxed);
                self.native = Some((manager, key));
                self.set(Capability::Available);
            }
            Err(error) => self.set(Capability::Error(error.to_string())),
        }
    }
    fn set(&self, capability: Capability) {
        if let Ok(mut status) = self.status.lock() {
            status.shortcut = capability;
        }
    }
}

impl Drop for Shortcuts {
    fn drop(&mut self) {
        self.active_id.store(0, Ordering::Relaxed);
        if let Some((manager, key)) = self.native.take() {
            let _ = manager.unregister(key);
        }
        #[cfg(target_os = "linux")]
        if let Some(stop) = self.portal.take() {
            self.generation.fetch_add(1, Ordering::Relaxed);
            let _ = stop.send(true);
        }
    }
}

/// Translate common native key names into the XDG shortcuts specification.
pub fn portal_shortcut_trigger(value: &str) -> Result<String, String> {
    let hotkey: HotKey = value
        .parse()
        .map_err(|e: global_hotkey::hotkey::HotKeyParseError| e.to_string())?;
    let key = hotkey.key.to_string();
    let symbol = match key.as_str() {
        "Space" => "space",
        "Enter" => "Return",
        "Backspace" => "BackSpace",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "PageUp" => "Prior",
        "PageDown" => "Next",
        "Escape" | "Tab" | "Delete" | "Insert" | "Home" | "End" => &key,
        "Comma" => "comma",
        "Period" => "period",
        "Slash" => "slash",
        "Backslash" => "backslash",
        "Minus" => "minus",
        "Equal" => "equal",
        "Semicolon" => "semicolon",
        "Quote" => "apostrophe",
        "Backquote" => "grave",
        "BracketLeft" => "bracketleft",
        "BracketRight" => "bracketright",
        name if name.starts_with("Key") => &name[3..],
        name if name.starts_with("Digit") => &name[5..],
        name if name.starts_with('F') && name[1..].parse::<u32>().is_ok() => name,
        _ => return Err(
            "Use a letter, digit, function key, or common navigation key for a Wayland shortcut"
                .into(),
        ),
    };
    let mut tokens: Vec<String> = [
        (Modifiers::CONTROL, "CTRL"),
        (Modifiers::ALT, "ALT"),
        (Modifiers::SHIFT, "SHIFT"),
        (Modifiers::SUPER, "LOGO"),
    ]
    .into_iter()
    .filter(|(modifier, _)| hotkey.mods.contains(*modifier))
    .map(|(_, name)| name.into())
    .collect();
    tokens.push(if key.starts_with("Key") {
        symbol.to_lowercase()
    } else {
        symbol.into()
    });
    Ok(tokens.join("+"))
}
