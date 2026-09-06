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

#[test]
fn four_completed_focus_sessions_lead_to_a_long_break_and_are_emitted_once() {
    use pomy_core::{Mode, SessionOutcome};
    let mut timer = Timer::new(TimerSettings {
        focus_minutes: 1,
        short_break_minutes: 1,
        ..Default::default()
    });
    let mut seconds = 0;
    for cycle in 1..=4 {
        timer.start(at(seconds)).unwrap();
        for _ in 0..60 {
            seconds += 1;
            timer.tick(at(seconds));
        }
        let records = timer.take_finished();
        assert_eq!(records.len(), 1);
        assert_eq!(
            (records[0].mode, records[0].duration_ms, records[0].outcome),
            (Mode::Focus, 60_000, SessionOutcome::Completed)
        );
        assert!(timer.take_finished().is_empty());
        timer.next_phase().unwrap();
        assert_eq!(
            timer.mode(),
            if cycle == 4 {
                Mode::LongBreak
            } else {
                Mode::ShortBreak
            }
        );
        if cycle < 4 {
            timer.start(at(seconds)).unwrap();
            for _ in 0..60 {
                seconds += 1;
                timer.tick(at(seconds));
            }
            timer.take_finished();
            timer.next_phase().unwrap();
        }
    }
}

#[test]
fn extended_work_can_be_saved_as_partial_while_discard_removes_unsaved_work() {
    use pomy_core::{Mode, SessionOutcome};
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(at(0)).unwrap();
    timer.extend(5).unwrap();
    assert_eq!(timer.remaining_ms(), 1_800_000);
    timer.finish_early(at(2)).unwrap();
    let records = timer.take_finished();
    assert_eq!(
        (
            records[0].duration_ms,
            records[0].outcome,
            timer.completed_focuses()
        ),
        (2_000, SessionOutcome::Partial, 0)
    );
    timer.set_mode(Mode::Focus).unwrap();
    timer.start(at(3)).unwrap();
    timer.discard();
    assert!(timer.take_finished().is_empty());
    assert_eq!(
        (timer.phase(), timer.remaining_ms()),
        (Phase::Ready, 1_500_000)
    );
}
