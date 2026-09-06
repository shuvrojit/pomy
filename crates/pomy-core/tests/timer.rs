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
