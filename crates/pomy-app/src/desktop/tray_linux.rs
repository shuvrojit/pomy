use super::*;
use ksni::blocking::TrayMethods;

pub(super) struct NativeTray {
    updates: mpsc::SyncSender<TrayModel>,
}
struct Tray {
    model: TrayModel,
    action: ActionSink,
    status: SharedStatus,
}
impl NativeTray {
    pub(super) fn new(action: ActionSink, status: SharedStatus) -> Self {
        let (updates, receiver) = mpsc::sync_channel(4);
        let worker_status = status.clone();
        let failure_action = action.clone();
        let result = std::thread::Builder::new()
            .name("pomy-tray".into())
            .spawn(move || {
                let tray = Tray {
                    model: TrayModel {
                        title: "Pomy".into(),
                        toggle: "Start / resume",
                        can_finish: false,
                        icon: icon_rgba(32),
                    },
                    action,
                    status: worker_status.clone(),
                };
                match tray.spawn() {
                    Ok(handle) => {
                        if let Ok(mut state) = worker_status.lock() {
                            state.tray = Capability::Available;
                        }
                        while let Ok(mut model) = receiver.recv() {
                            // Publish the newest countdown after a slow tray-host response.
                            while let Ok(latest) = receiver.try_recv() {
                                model = latest;
                            }
                            handle.update(|tray| tray.model = model);
                        }
                        handle.shutdown().wait();
                    }
                    Err(error) => {
                        if let Ok(mut state) = worker_status.lock() {
                            state.tray = Capability::Unavailable(error.to_string());
                        }
                        failure_action(DesktopAction::TrayLost);
                    }
                }
            });
        if let Err(error) = result
            && let Ok(mut state) = status.lock()
        {
            state.tray = Capability::Error(error.to_string());
        }
        Self { updates }
    }
    pub(super) fn update(&mut self, model: TrayModel) -> bool {
        // A full queue must be retried, including when the final state is paused.
        self.updates.try_send(model).is_ok()
    }
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "org.pomy.Pomy".into()
    }
    fn title(&self) -> String {
        self.model.title.clone()
    }
    fn activate(&mut self, _: i32, _: i32) {
        (self.action)(DesktopAction::ToggleWindow);
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let mut bytes = self.model.icon.clone();
        for pixel in bytes.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        vec![ksni::Icon {
            width: 32,
            height: 32,
            data: bytes,
        }]
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.model.title.clone(),
            ..Default::default()
        }
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        [
            ("Show Pomy", DesktopAction::Show, true),
            ("Quick note", DesktopAction::QuickNote, true),
            (self.model.toggle, DesktopAction::Toggle, true),
            (
                "Finish / skip",
                DesktopAction::Finish,
                self.model.can_finish,
            ),
            ("Settings", DesktopAction::Settings, true),
            ("Quit", DesktopAction::Quit, true),
        ]
        .into_iter()
        .map(|(label, action, enabled)| {
            ksni::menu::StandardItem {
                label: label.into(),
                enabled,
                activate: Box::new(move |tray: &mut Self| (tray.action)(action)),
                ..Default::default()
            }
            .into()
        })
        .collect()
    }
    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        if let Ok(mut status) = self.status.lock() {
            status.tray = Capability::Unavailable(format!("Tray host disconnected: {reason:?}"));
        }
        (self.action)(DesktopAction::TrayLost);
        true
    }
    fn watcher_online(&self) {
        if let Ok(mut status) = self.status.lock() {
            status.tray = Capability::Available;
        }
    }
}
