use super::*;
use tray_icon::{
    TrayIcon, TrayIconBuilder,
    menu::{Menu, MenuEvent, MenuItem},
};

pub(super) struct NativeTray {
    icon: Option<TrayIcon>,
    toggle: MenuItem,
    finish: MenuItem,
    status: SharedStatus,
}
impl NativeTray {
    pub(super) fn new(action: ActionSink, status: SharedStatus) -> Self {
        let menu = Menu::new();
        let show = MenuItem::with_id("pomy-show", "Show Pomy", true, None);
        let quick_note = MenuItem::with_id("pomy-quick-note", "Quick note", true, None);
        let toggle = MenuItem::with_id("pomy-toggle", "Start / resume", true, None);
        let finish = MenuItem::with_id("pomy-finish", "Finish / skip", false, None);
        let settings = MenuItem::with_id("pomy-settings", "Settings", true, None);
        let quit = MenuItem::with_id("pomy-quit", "Quit", true, None);
        let result = (|| -> Result<TrayIcon, String> {
            menu.append_items(&[&show, &quick_note, &toggle, &finish, &settings, &quit])
                .map_err(|e| e.to_string())?;
            let icon =
                tray_icon::Icon::from_rgba(icon_rgba(32), 32, 32).map_err(|e| e.to_string())?;
            TrayIconBuilder::new()
                .with_id("pomy-tray")
                .with_tooltip("Pomy")
                .with_icon(icon)
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .map_err(|e| e.to_string())
        })();
        let click = action.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let event = match event.id.as_ref() {
                "pomy-show" => DesktopAction::Show,
                "pomy-quick-note" => DesktopAction::QuickNote,
                "pomy-toggle" => DesktopAction::Toggle,
                "pomy-finish" => DesktopAction::Finish,
                "pomy-settings" => DesktopAction::Settings,
                "pomy-quit" => DesktopAction::Quit,
                _ => return,
            };
            action(event);
        }));
        tray_icon::TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                tray_icon::TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                }
            ) {
                click(DesktopAction::ToggleWindow);
            }
        }));
        let icon = match result {
            Ok(icon) => {
                if let Ok(mut state) = status.lock() {
                    state.tray = Capability::Available;
                }
                Some(icon)
            }
            Err(error) => {
                if let Ok(mut state) = status.lock() {
                    state.tray = Capability::Error(error);
                }
                None
            }
        };
        Self {
            icon,
            toggle,
            finish,
            status,
        }
    }
    pub(super) fn update(&mut self, model: TrayModel) -> bool {
        self.toggle.set_text(model.toggle);
        self.finish.set_enabled(model.can_finish);
        let Some(icon) = &self.icon else {
            return true;
        };
        let result = (|| -> Result<(), String> {
            let frame = tray_icon::Icon::from_rgba(model.icon, 32, 32)
                .map_err(|error| error.to_string())?;
            icon.set_icon(Some(frame))
                .map_err(|error| error.to_string())?;
            icon.set_tooltip(Some(&model.title))
                .map_err(|error| error.to_string())
        })();
        if let Ok(mut status) = self.status.lock() {
            status.tray = match &result {
                Ok(()) => Capability::Available,
                Err(error) => Capability::Error(error.clone()),
            };
        }
        result.is_ok()
    }
}
