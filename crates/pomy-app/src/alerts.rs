use pomy_core::{Mode, Preferences, Session, SessionOutcome};

#[derive(Clone, Debug)]
pub struct CompletionAlert {
    pub message: Option<String>,
    pub sound: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AlertStatus {
    pub notification: Option<Result<(), String>>,
    pub sound: Option<Result<(), String>>,
}

impl CompletionAlert {
    pub fn for_session(session: &Session, preferences: &Preferences) -> Option<Self> {
        if session.outcome != SessionOutcome::Completed
            || (!preferences.notifications && !preferences.sound)
        {
            return None;
        }
        Some(Self {
            message: preferences.notifications.then(|| {
                match session.mode {
                    Mode::Focus => "Focus complete. Take a break.",
                    _ => "Break complete. Ready for your next task?",
                }
                .into()
            }),
            sound: preferences.sound,
        })
    }
    pub(crate) fn deliver(&self) -> AlertStatus {
        let sound = self.sound.then(|| {
            use rodio::Source;
            let mut stream =
                rodio::OutputStreamBuilder::open_default_stream().map_err(|e| e.to_string())?;
            stream.log_on_drop(false);
            let sink = rodio::Sink::connect_new(stream.mixer());
            sink.append(
                rodio::source::SineWave::new(660.0)
                    .take_duration(std::time::Duration::from_millis(350))
                    .fade_in(std::time::Duration::from_millis(25))
                    .amplify(0.12),
            );
            sink.sleep_until_end();
            Ok(())
        });
        let notification = self.message.as_ref().map(|message| {
            let mut notification = notify_rust::Notification::new();
            notification
                .appname("Pomy")
                .summary("Pomy")
                .body(message)
                .timeout(8_000);
            #[cfg(target_os = "linux")]
            notification.hint(notify_rust::Hint::SuppressSound(true));
            #[cfg(target_os = "windows")]
            notification.app_id("org.pomy.Pomy");
            #[cfg(target_os = "macos")]
            notify_rust::set_application("org.pomy.Pomy").map_err(|e| e.to_string())?;
            notification.show().map(|_| ()).map_err(|e| e.to_string())
        });
        AlertStatus {
            notification,
            sound,
        }
    }
}
