use super::*;
use std::{cell::RefCell, sync::mpsc, time::Duration};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            RemoteDesktop::{WTSRegisterSessionNotification, WTSUnRegisterSessionNotification},
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

thread_local! { static CALLBACK: RefCell<Option<Callback>> = RefCell::new(None); }
pub(super) struct Watcher {
    thread_id: u32,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Watcher {
    pub(super) fn new(callback: Callback, status: Status) -> Result<Self, String> {
        let (ready, receiver) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("pomy-session-events".into())
            .spawn(move || {
                CALLBACK.with(|slot| *slot.borrow_mut() = Some(callback.clone()));
                // A hidden window owned by this application receives OS broadcasts.
                // This does not hook or access any other process's address space.
                unsafe {
                    let result = (|| -> windows::core::Result<HWND> {
                        let module = GetModuleHandleW(None)?;
                        let class = WNDCLASSW {
                            lpfnWndProc: Some(window_proc),
                            hInstance: module.into(),
                            lpszClassName: w!("PomySessionEvents"),
                            ..Default::default()
                        };
                        RegisterClassW(&class);
                        CreateWindowExW(
                            WINDOW_EX_STYLE::default(),
                            w!("PomySessionEvents"),
                            w!("Pomy events"),
                            WS_OVERLAPPED,
                            0,
                            0,
                            0,
                            0,
                            None,
                            None,
                            Some(module.into()),
                            None,
                        )
                    })();
                    let window = match result {
                        Ok(window) => window,
                        Err(error) => {
                            let _ = ready.send(Err(error.to_string()));
                            return;
                        }
                    };
                    let _ = WTSRegisterSessionNotification(window, 0); // This session only.
                    if ready.send(Ok(GetCurrentThreadId())).is_err() {
                        let _ = DestroyWindow(window);
                        return;
                    }
                    let mut message = MSG::default();
                    loop {
                        let result = GetMessageW(&mut message, None, 0, 0).0;
                        if result <= 0 {
                            if result < 0 {
                                if let Ok(mut status) = status.lock() {
                                    *status = fallback("Windows event loop stopped");
                                }
                                callback(DesktopEvent::Pause(PauseReason::SystemInterruption));
                            }
                            break;
                        }
                        let _ = TranslateMessage(&message);
                        DispatchMessageW(&message);
                    }
                    let _ = WTSUnRegisterSessionNotification(window);
                    let _ = DestroyWindow(window);
                }
                CALLBACK.with(|slot| *slot.borrow_mut() = None);
            })
            .map_err(|e| e.to_string())?;
        let thread_id = receiver
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Windows event window did not start")??;
        Ok(Self {
            thread_id,
            worker: Some(worker),
        })
    }
}
impl Drop for Watcher {
    fn drop(&mut self) {
        unsafe {
            let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let event = match (message, wparam.0 as u32) {
        (WM_POWERBROADCAST, PBT_APMSUSPEND | PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => {
            Some(DesktopEvent::Pause(PauseReason::Sleeping))
        }
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => Some(DesktopEvent::LockChanged(Some(true))),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Some(DesktopEvent::LockChanged(Some(false))),
        (
            WM_WTSSESSION_CHANGE,
            WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOGOFF,
        )
        | (WM_QUERYENDSESSION, _) => Some(DesktopEvent::Pause(PauseReason::SystemInterruption)),
        _ => None,
    };
    if let Some(event) = event {
        if let Some(callback) = CALLBACK.with(|slot| slot.borrow().clone()) {
            callback(event);
        }
        return LRESULT(1);
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
