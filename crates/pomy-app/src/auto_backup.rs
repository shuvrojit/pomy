use crate::AutoBackupStatus;
use chrono::{DateTime, TimeDelta};
use pomy_core::AutoBackupSettings;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use uuid::Uuid;

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Saved {
    directory: String,
    last_success_ms: Option<i64>,
}

struct Completion {
    generation: u64,
    result: Result<(), String>,
}

pub(crate) struct AutoBackup {
    metadata_path: PathBuf,
    saved: Saved,
    configured: Option<AutoBackupSettings>,
    generation: u64,
    retry_after_ms: Option<i64>,
    receiver: Option<Receiver<Completion>>,
    error: Option<String>,
}

impl AutoBackup {
    pub(crate) fn open(database: &Path) -> Self {
        let metadata_path = database.with_extension("auto-backup.json");
        let saved = fs::read(&metadata_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            metadata_path,
            saved,
            configured: None,
            generation: 0,
            retry_after_ms: None,
            receiver: None,
            error: None,
        }
    }

    pub(crate) fn status(&self, interval_minutes: u32) -> AutoBackupStatus {
        let last_success = self
            .saved
            .last_success_ms
            .and_then(DateTime::from_timestamp_millis);
        let next_due = if self.receiver.is_none()
            && self
                .configured
                .as_ref()
                .is_some_and(|settings| settings.enabled)
        {
            self.retry_after_ms
                .and_then(DateTime::from_timestamp_millis)
                .or_else(|| {
                    last_success.and_then(|last| {
                        last.checked_add_signed(TimeDelta::minutes(interval_minutes.into()))
                    })
                })
        } else {
            None
        };
        AutoBackupStatus {
            last_success,
            next_due,
            error: self.error.clone(),
            in_progress: self.receiver.is_some(),
        }
    }

    pub(crate) fn should_start(&self, settings: &AutoBackupSettings, now_ms: i64) -> bool {
        settings.enabled
            && self.receiver.is_none()
            && self.retry_after_ms.is_none_or(|due| now_ms >= due)
            && (self.configured.as_ref() != Some(settings)
                || self.saved.directory != settings.directory
                || self.saved.last_success_ms.is_none_or(|last| {
                    now_ms.saturating_sub(last) >= i64::from(settings.interval_minutes) * 60_000
                }))
    }

    pub(crate) fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.saved.last_success_ms = None;
        self.retry_after_ms = None;
        if let Err(error) = self.persist_saved() {
            self.error = Some(error);
        }
    }

    pub(crate) fn configure(&mut self, settings: &AutoBackupSettings) {
        if self.configured.as_ref() != Some(settings) {
            let reenabled = self
                .configured
                .as_ref()
                .is_some_and(|old| !old.enabled && settings.enabled);
            self.generation = self.generation.wrapping_add(1);
            self.configured = Some(settings.clone());
            self.retry_after_ms = None;
            self.error = None;
            if reenabled || self.saved.directory != settings.directory {
                self.saved.directory = settings.directory.clone();
                self.saved.last_success_ms = None;
                if let Err(error) = self.persist_saved() {
                    self.error = Some(error);
                }
            }
        }
    }

    pub(crate) fn tick(
        &mut self,
        settings: &AutoBackupSettings,
        now_ms: i64,
        json: Option<Result<String, String>>,
    ) {
        self.configure(settings);
        self.poll(now_ms);
        if !settings.enabled
            || self.receiver.is_some()
            || self.retry_after_ms.is_some_and(|due| now_ms < due)
        {
            return;
        }
        let due = self.saved.last_success_ms.is_none_or(|last| {
            now_ms.saturating_sub(last) >= i64::from(settings.interval_minutes) * 60_000
        });
        if !due {
            return;
        }
        let Some(json) = json else {
            return;
        };
        let json = match json {
            Ok(json) => json,
            Err(error) => {
                self.error = Some(error);
                self.retry_after_ms = Some(now_ms.saturating_add(60_000));
                return;
            }
        };
        self.error = None;
        let directory = PathBuf::from(&settings.directory);
        let generation = self.generation;
        let (sender, receiver) = mpsc::channel();
        match thread::Builder::new()
            .name("pomy-auto-backup".into())
            .spawn(move || {
                let result = write_backup(&directory, &json, now_ms);
                let _ = sender.send(Completion { generation, result });
            }) {
            Ok(_) => self.receiver = Some(receiver),
            Err(error) => {
                self.error = Some(error.to_string());
                self.retry_after_ms = Some(now_ms.saturating_add(60_000));
            }
        }
    }

    fn poll(&mut self, now_ms: i64) {
        let Some(receiver) = self.receiver.as_ref() else {
            return;
        };
        let completion = match receiver.try_recv() {
            Ok(completion) => Some(completion),
            Err(TryRecvError::Disconnected) => Some(Completion {
                generation: self.generation,
                result: Err("Backup worker stopped unexpectedly".into()),
            }),
            Err(TryRecvError::Empty) => None,
        };
        let Some(completion) = completion else {
            return;
        };
        self.receiver = None;
        if completion.generation != self.generation {
            return;
        }
        match completion.result {
            Ok(()) => {
                let prior = self.saved.last_success_ms;
                self.saved.last_success_ms = Some(now_ms);
                match self.persist_saved() {
                    Ok(()) => {
                        self.error = None;
                        self.retry_after_ms = None;
                    }
                    Err(error) => {
                        self.saved.last_success_ms = prior;
                        self.error = Some(error);
                        self.retry_after_ms = Some(now_ms.saturating_add(60_000));
                    }
                }
            }
            Err(error) => {
                self.error = Some(error);
                self.retry_after_ms = Some(now_ms.saturating_add(60_000));
            }
        }
    }

    fn persist_saved(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec(&self.saved).map_err(|error| error.to_string())?;
        let parent = self
            .metadata_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let mut temporary = tempfile::Builder::new()
            .prefix(".pomy-state-")
            .tempfile_in(parent)
            .map_err(|error| error.to_string())?;
        temporary
            .write_all(&bytes)
            .map_err(|error| error.to_string())?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| error.to_string())?;
        temporary
            .persist(&self.metadata_path)
            .map_err(|error| error.error.to_string())?;
        Ok(())
    }
}

fn write_backup(directory: &Path, json: &str, timestamp_ms: i64) -> Result<(), String> {
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let timestamp =
        DateTime::from_timestamp_millis(timestamp_ms).ok_or("Invalid system timestamp")?;
    let name = format!(
        "pomy-backup-{}-{}.json",
        timestamp.format("%Y%m%dT%H%M%S%.3fZ"),
        Uuid::new_v4()
    );
    let mut temporary = tempfile::Builder::new()
        .prefix(".pomy-backup-")
        .tempfile_in(directory)
        .map_err(|error| error.to_string())?;
    temporary
        .write_all(json.as_bytes())
        .map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    let destination = directory.join(name);
    temporary
        .persist_noclobber(&destination)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}
