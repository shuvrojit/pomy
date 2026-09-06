use std::{
    os::fd::AsRawFd,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1, ext_idle_notifier_v1,
};

#[derive(Default)]
struct Reading {
    ready: bool,
    idle_since: Option<u64>,
}
struct State {
    reading: Arc<Mutex<Reading>>,
}
pub(crate) struct IdleMonitor {
    reading: Arc<Mutex<Reading>>,
    stop: Arc<AtomicBool>,
}

impl IdleMonitor {
    pub(crate) fn start() -> Self {
        let reading = Arc::new(Mutex::new(Reading::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_reading = reading.clone();
        let worker_stop = stop.clone();
        let _ = std::thread::Builder::new()
            .name("pomy-wayland-idle".into())
            .spawn(move || {
                let _ = listen(worker_reading.clone(), worker_stop);
                if let Ok(mut reading) = worker_reading.lock() {
                    reading.ready = false;
                }
            });
        Self { reading, stop }
    }
    pub(crate) fn idle_ms(&self) -> Option<u64> {
        let reading = self.reading.lock().ok()?;
        reading.ready.then(|| {
            reading
                .idle_since
                .map(|since| crate::stamp().monotonic_ms.saturating_sub(since) + 1_000)
                .unwrap_or(0)
        })
    }
}
impl Drop for IdleMonitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn listen(
    reading: Arc<Mutex<Reading>>,
    stop: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let notifier: ext_idle_notifier_v1::ExtIdleNotifierV1 = globals.bind(&handle, 1..=2, ())?;
    let seat: wl_seat::WlSeat = globals.bind(&handle, 1..=8, ())?;
    let notification = notifier.get_idle_notification(1_000, &seat, &handle, ());
    let mut state = State { reading };
    queue.roundtrip(&mut state)?;
    if let Ok(mut reading) = state.reading.lock() {
        reading.ready = true;
    }
    while !stop.load(Ordering::Relaxed) {
        queue.dispatch_pending(&mut state)?;
        queue.flush()?;
        if let Some(guard) = queue.prepare_read() {
            let mut poll = libc::pollfd {
                fd: connection.backend().poll_fd().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // Poll only this client's own Wayland socket, with a bounded wait so
            // shutdown can stop observation without touching another process.
            let result = unsafe { libc::poll(&mut poll, 1, 250) };
            if result > 0 {
                guard.read()?;
            } else if result < 0
                && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted
            {
                return Err(std::io::Error::last_os_error().into());
            }
        }
    }
    notification.destroy();
    notifier.destroy();
    Ok(())
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore ext_idle_notifier_v1::ExtIdleNotifierV1);
impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Ok(mut reading) = state.reading.lock() {
            match event {
                ext_idle_notification_v1::Event::Idled => {
                    reading.idle_since = Some(crate::stamp().monotonic_ms)
                }
                ext_idle_notification_v1::Event::Resumed => reading.idle_since = None,
                _ => {}
            }
        }
    }
}
