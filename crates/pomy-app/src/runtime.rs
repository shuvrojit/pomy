use crate::{Command, Engine, Snapshot};
use pomy_platform::{Monitor, NativeSource, stamp};
use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tokio::sync::watch;

type Reply = mpsc::SyncSender<Result<Snapshot, String>>;
enum Message {
    Command(Command, Option<Reply>),
    Shutdown(mpsc::SyncSender<Result<(), String>>),
}

pub struct Runtime {
    sender: mpsc::Sender<Message>,
    snapshots: watch::Receiver<Snapshot>,
    stopped: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
    alerts: Arc<Mutex<crate::AlertStatus>>,
    interruptions: pomy_platform::InterruptionWatcher,
}

impl Runtime {
    pub fn start(
        path: impl AsRef<Path>,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, String> {
        let mut engine = Engine::open(path)?;
        let initial = engine.snapshot();
        let (sender, receiver) = mpsc::channel();
        let event_sender = sender.clone();
        let interruptions = pomy_platform::InterruptionWatcher::start(Arc::new(move |event| {
            let _ = event_sender.send(Message::Command(Command::DesktopEvent(event), None));
        }));
        let preferences = Arc::new(Mutex::new((initial.state.preferences.clone(), 0_u64)));
        let stopped = Arc::new(AtomicBool::new(false));
        let (sample_tx, sample_rx) = mpsc::sync_channel(1);
        let sampler_stopped = stopped.clone();
        let sampler_preferences = preferences.clone();
        thread::Builder::new()
            .name("pomy-desktop-observer".into())
            .spawn(move || {
                let mut monitor = Monitor::new(NativeSource::new());
                while !sampler_stopped.load(Ordering::Relaxed) {
                    let Ok((generation, prefs)) = sampler_preferences
                        .lock()
                        .map(|settings| (settings.1, settings.0.clone()))
                    else {
                        break;
                    };
                    let sample = monitor.poll(&prefs);
                    let _ = sample_tx.try_send((stamp(), generation, sample));
                    thread::sleep(Duration::from_secs(1));
                }
            })
            .map_err(|e| e.to_string())?;
        let (snapshot_tx, snapshots) = watch::channel(initial);
        let worker_stopped = stopped.clone();
        let alerts = Arc::new(Mutex::new(crate::AlertStatus::default()));
        let alert_status = alerts.clone();
        let alert_wake = wake.clone();
        let (alert_tx, alert_rx) = mpsc::channel::<crate::CompletionAlert>();
        thread::Builder::new()
            .name("pomy-completion-alerts".into())
            .spawn(move || {
                while let Ok(alert) = alert_rx.recv() {
                    let result = alert.deliver();
                    if let Ok(mut status) = alert_status.lock() {
                        *status = result;
                    }
                    if let Some(wake) = &alert_wake {
                        wake();
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        let worker = thread::Builder::new()
            .name("pomy-session-engine".into())
            .spawn(move || {
                let mut deadline = Instant::now() + Duration::from_secs(1);
                loop {
                    match receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    {
                        Ok(Message::Command(command, reply)) => {
                            let result = engine.dispatch(command, stamp());
                            refresh_sampler_preferences(&preferences, &engine.snapshot());
                            if let Some(reply) = reply {
                                let _ = reply.send(result.map(|_| engine.snapshot()));
                            }
                        }
                        Ok(Message::Shutdown(reply)) => {
                            let result = engine.dispatch(Command::Pause, stamp());
                            let _ = reply.send(result);
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => {
                            let _ = engine.dispatch(Command::Pause, stamp());
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    if Instant::now() >= deadline {
                        let now = stamp();
                        let generation = preferences.lock().map(|settings| settings.1).ok();
                        let sample = sample_rx
                            .try_iter()
                            .last()
                            .filter(|(observed, observed_generation, _)| {
                                // A sample queued before sleep is stale even when
                                // very little awake time has passed since capture.
                                let age = match (now.continuous_ms, observed.continuous_ms) {
                                    (Some(current), Some(previous)) => {
                                        current.checked_sub(previous)
                                    }
                                    _ => now.elapsed_since(*observed),
                                };
                                Some(*observed_generation) == generation
                                    && age.is_some_and(|elapsed| elapsed <= 2_000)
                            })
                            .map(|(_, _, sample)| sample);
                        let _ = engine.tick(now, sample);
                        deadline = Instant::now() + Duration::from_secs(1);
                    }
                    let snapshot = engine.snapshot();
                    for session in engine.take_completions() {
                        if let Some(alert) = crate::CompletionAlert::for_session(
                            &session,
                            &snapshot.state.preferences,
                        ) {
                            let _ = alert_tx.send(alert);
                        }
                    }
                    refresh_sampler_preferences(&preferences, &snapshot);
                    snapshot_tx.send_replace(snapshot);
                    if let Some(wake) = &wake {
                        wake();
                    }
                }
                worker_stopped.store(true, Ordering::Relaxed);
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            sender,
            snapshots,
            stopped,
            worker: Some(worker),
            alerts,
            interruptions,
        })
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.snapshots.borrow().clone();
        snapshot.capabilities.sleep = self.interruptions.capability();
        snapshot
    }
    pub fn alert_status(&self) -> crate::AlertStatus {
        self.alerts.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn send(&self, command: Command) -> Result<(), String> {
        self.sender
            .send(Message::Command(command, None))
            .map_err(|_| "Session service stopped".into())
    }
    pub fn request(&self, command: Command) -> Result<Snapshot, String> {
        let (sender, receiver) = mpsc::sync_channel(1);
        self.sender
            .send(Message::Command(command, Some(sender)))
            .map_err(|_| "Session service stopped")?;
        receiver
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "Session service did not respond")?
    }
    pub fn shutdown(mut self) -> Result<(), String> {
        self.stop()
    }
    fn stop(&mut self) -> Result<(), String> {
        if self.worker.is_none() {
            return Ok(());
        }
        let (sender, receiver) = mpsc::sync_channel(1);
        self.sender
            .send(Message::Shutdown(sender))
            .map_err(|_| "Session service stopped")?;
        let result = receiver
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| "Session service did not finish saving")?;
        self.stopped.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| "Session service failed during shutdown")?;
        }
        result
    }
}

fn refresh_sampler_preferences(
    shared: &Arc<Mutex<(pomy_core::Preferences, u64)>>,
    snapshot: &Snapshot,
) {
    if let Ok(mut current) = shared.lock()
        && current.0 != snapshot.state.preferences
    {
        current.0 = snapshot.state.preferences.clone();
        current.1 = current.1.wrapping_add(1);
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
