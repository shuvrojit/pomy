use std::{
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Own the data-directory lock and receive launcher requests without opening a second database.
pub(crate) struct Instance {
    _lock: File,
    request: PathBuf,
}

impl Instance {
    /// A second launch asks the owner to show its window, then exits.
    pub(crate) fn acquire(directory: &Path) -> io::Result<Option<Self>> {
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(directory.join("pomy.lock"))?;
        let request = directory.join("pomy.show-request");
        match fs2::FileExt::try_lock_exclusive(&lock) {
            Ok(()) => {
                let instance = Self {
                    _lock: lock,
                    request,
                };
                // The initial window also fulfills any request left by a previous run.
                instance.take_show_request()?;
                Ok(Some(instance))
            }
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                let mut options = OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                match options.open(&request) {
                    Ok(_) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
                let deadline = Instant::now() + Duration::from_secs(5);
                while request.try_exists()? {
                    if Instant::now() >= deadline {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "Pomy is already running, but did not respond to the request to reopen. Try its tray menu.",
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn take_show_request(&self) -> io::Result<bool> {
        match std::fs::remove_file(&self.request) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
}
