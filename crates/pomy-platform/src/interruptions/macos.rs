use super::*;
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceSessionDidResignActiveNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol};
use std::ptr::NonNull;

pub(super) struct Watcher {
    center: Retained<NSNotificationCenter>,
    tokens: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
}
impl Watcher {
    pub(super) fn new(callback: Callback, _: Status) -> Result<Self, String> {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let mut tokens = Vec::new();
        // The notification center retains each sendable block. Keep its observer
        // tokens alive until Drop, then unregister them before releasing ownership.
        unsafe {
            for (name, reason) in [
                (NSWorkspaceWillSleepNotification, PauseReason::Sleeping),
                (NSWorkspaceDidWakeNotification, PauseReason::Sleeping),
                (
                    NSWorkspaceSessionDidResignActiveNotification,
                    PauseReason::SystemInterruption,
                ),
            ] {
                let callback = callback.clone();
                let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| {
                    callback(DesktopEvent::Pause(reason))
                });
                tokens.push(center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    None,
                    None,
                    &block,
                ));
            }
        }
        Ok(Self { center, tokens })
    }
}
impl Drop for Watcher {
    fn drop(&mut self) {
        for token in &self.tokens {
            unsafe {
                self.center.removeObserver(token.as_ref());
            }
        }
    }
}
