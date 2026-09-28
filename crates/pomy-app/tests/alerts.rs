use pomy::{Command, CompletionAlert, Engine};
use pomy_core::{Preferences, Stamp, TimerSettings};

#[test]
fn only_durable_completions_produce_alerts_and_each_channel_respects_its_preference() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let at = |second: u64| Stamp {
        continuous_ms: None,
        monotonic_ms: second * 1_000,
        unix_ms: second as i64 * 1_000,
    };
    engine
        .dispatch(
            Command::ConfigureTimer(TimerSettings {
                focus_minutes: 1,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    for second in 1..=60 {
        engine.tick(at(second), None).unwrap();
    }
    let completed = engine.take_completions().remove(0);
    let alert = CompletionAlert::for_session(
        &completed,
        &Preferences {
            sound: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        alert.message.as_deref(),
        Some("Focus complete. Take a break.")
    );
    assert!(!alert.sound);
    assert!(
        CompletionAlert::for_session(
            &completed,
            &Preferences {
                notifications: false,
                sound: false,
                ..Default::default()
            }
        )
        .is_none()
    );
    assert!(engine.take_completions().is_empty());
}
