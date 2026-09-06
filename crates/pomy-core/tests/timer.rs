use pomy_core::{Phase, Stamp, Timer, TimerSettings};

fn at(seconds: u64) -> Stamp {
    Stamp {
        monotonic_ms: seconds * 1_000,
        unix_ms: 1_700_000_000_000 + seconds as i64 * 1_000,
    }
}

#[test]
fn a_new_focus_session_counts_elapsed_time() {
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(at(0)).unwrap();
    timer.tick(at(1));
    assert_eq!(
        (timer.phase(), timer.remaining_ms()),
        (Phase::Running, 1_499_000)
    );
}

#[test]
fn manual_pause_excludes_time_away_and_resume_continues() {
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(at(0)).unwrap();
    timer.pause(at(3), pomy_core::PauseReason::Manual);
    timer.tick(at(300));
    timer.resume(at(300)).unwrap();
    timer.tick(at(301));
    assert_eq!(timer.remaining_ms(), 1_496_000);
}

#[test]
fn missed_sleep_pauses_before_expiring_and_recovery_never_counts_offline_time() {
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(at(0)).unwrap();
    timer.tick(at(1));
    timer.tick(at(1800));
    assert_eq!(
        (timer.phase(), timer.remaining_ms(), timer.pause_reason()),
        (
            Phase::Paused,
            1_499_000,
            Some(pomy_core::PauseReason::SystemInterruption)
        )
    );
    timer.resume(at(1800)).unwrap();
    let serialized = serde_json::to_string(&timer).unwrap();
    let mut recovered: Timer = serde_json::from_str(&serialized).unwrap();
    recovered.recover();
    recovered.tick(at(4000));
    assert_eq!(
        (recovered.phase(), recovered.remaining_ms()),
        (Phase::Paused, 1_499_000)
    );
}
