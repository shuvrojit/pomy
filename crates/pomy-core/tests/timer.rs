use pomy_core::{Phase, Stamp, Timer, TimerSettings};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: Some(seconds * 1_000),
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
fn an_imported_large_completion_counter_cannot_overflow_on_completion() {
    let timer = Timer::new(TimerSettings {
        focus_minutes: 1,
        ..Default::default()
    });
    let mut checkpoint = serde_json::to_value(timer).unwrap();
    checkpoint["completed_focuses"] = serde_json::json!(u32::MAX);
    let mut timer: Timer = serde_json::from_value(checkpoint).unwrap();
    timer.start(at(0)).unwrap();
    for second in 1..=60 {
        timer.tick(at(second));
    }
    assert_eq!(timer.phase(), Phase::Completed);
    assert_eq!(timer.take_finished().len(), 1);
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
    // The awake clock barely advances during sleep; the continuous clock advances 30 minutes.
    let woke = Stamp {
        continuous_ms: Some(1_800_000),
        monotonic_ms: 2_000,
        unix_ms: at(1800).unix_ms,
    };
    timer.tick(woke);
    assert_eq!(
        (timer.phase(), timer.remaining_ms(), timer.pause_reason()),
        (
            Phase::Paused,
            1_499_000,
            Some(pomy_core::PauseReason::SystemInterruption)
        )
    );
    timer.resume(woke).unwrap();
    // Checkpoints from older versions only contained the original monotonic reading.
    let mut checkpoint = serde_json::to_value(&timer).unwrap();
    checkpoint["last"]
        .as_object_mut()
        .unwrap()
        .remove("continuous_ms");
    let mut recovered: Timer = serde_json::from_value(checkpoint).unwrap();
    recovered.recover();
    recovered.tick(at(4000));
    assert_eq!(
        (recovered.phase(), recovered.remaining_ms()),
        (Phase::Paused, 1_499_000)
    );
    recovered.resume(at(4000)).unwrap();
    recovered.tick(at(4001));
    assert_eq!(
        (recovered.phase(), recovered.remaining_ms()),
        (Phase::Running, 1_498_000)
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

#[test]
fn switching_tasks_splits_focus_without_double_counting_or_counting_pauses() {
    use pomy_core::{FocusTarget, PauseReason};
    use uuid::Uuid;
    let board = Uuid::new_v4();
    let a = FocusTarget {
        board_id: board,
        task_id: Some(Uuid::new_v4()),
    };
    let b = FocusTarget {
        board_id: board,
        task_id: Some(Uuid::new_v4()),
    };
    let mut timer = Timer::new(TimerSettings::default());
    timer.select_target(Some(a.clone()), at(0));
    timer.start(at(0)).unwrap();
    timer.select_target(None, at(2));
    timer.select_target(Some(b.clone()), at(3));
    timer.pause(at(4), PauseReason::Manual);
    timer.resume(at(100)).unwrap();
    timer.finish_early(at(101)).unwrap();
    let session = timer.take_finished().remove(0);
    assert_eq!(session.duration_ms, 5_000);
    assert_eq!(session.time_for_task(a.task_id.unwrap()), 2_000);
    assert_eq!(session.time_for_task(b.task_id.unwrap()), 2_000);
    assert_eq!(session.unassigned_ms(), 1_000);
    assert_eq!(
        session
            .allocations
            .iter()
            .map(|a| a.duration_ms)
            .sum::<u64>(),
        5_000
    );
}

#[test]
fn configured_automatic_transitions_start_breaks_but_invalid_durations_are_rejected() {
    use pomy_core::Mode;
    let mut timer = Timer::new(TimerSettings::default());
    let invalid = TimerSettings {
        focus_minutes: 0,
        ..Default::default()
    };
    assert!(timer.configure(invalid).is_err());
    timer
        .configure(TimerSettings {
            focus_minutes: 1,
            auto_start: true,
            ..Default::default()
        })
        .unwrap();
    timer.start(at(0)).unwrap();
    for seconds in 1..=60 {
        timer.tick(at(seconds));
    }
    assert_eq!(
        (timer.mode(), timer.phase(), timer.remaining_ms()),
        (Mode::ShortBreak, Phase::Running, 300_000)
    );
    assert_eq!(timer.take_finished().len(), 1);
    assert!(timer.configure(TimerSettings::default()).is_err());
}

#[test]
fn finishing_at_expiry_does_not_finish_the_automatically_started_break() {
    use pomy_core::Mode;
    let mut timer = Timer::new(TimerSettings {
        focus_minutes: 1,
        auto_start: true,
        ..Default::default()
    });
    timer.start(at(0)).unwrap();
    for second in 1..60 {
        timer.tick(at(second));
    }
    timer.finish_early(at(60)).unwrap();
    assert_eq!(
        (timer.mode(), timer.phase()),
        (Mode::ShortBreak, Phase::Running)
    );
    assert_eq!(timer.take_finished().len(), 1);
}

#[test]
fn a_new_session_never_inherits_the_previous_sessions_activity() {
    use pomy_core::Activity;
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(at(0)).unwrap();
    timer.observe(
        Activity::App {
            name: "Editor".into(),
            title: None,
        },
        at(0),
    );
    timer.finish_early(at(1)).unwrap();
    timer.take_finished();
    timer.set_mode(pomy_core::Mode::Focus).unwrap();
    timer.start(at(2)).unwrap();
    timer.tick(at(3));
    assert!(matches!(
        timer.session().unwrap().activities[0].activity,
        Activity::Unknown(_)
    ));
}
