use pomy::{Command, Engine};
use pomy_core::{Activity, Phase, Preferences, Stamp};
use pomy_platform::{Capabilities, PlatformSample};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: Some(seconds * 1_000),
        monotonic_ms: seconds * 1_000,
        unix_ms: 1_700_000_000_000 + seconds as i64 * 1_000,
    }
}

#[test]
fn delayed_heartbeat_during_work_does_not_pause_the_task() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Read a chapter".into(),
            },
            at(0),
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine.dispatch(Command::FocusTask(task), at(0)).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.tick(at(1), None).unwrap();
    // Both clocks advance together: the worker was delayed, without a sleep/lock event.
    engine.tick(at(7), None).unwrap();
    let snapshot = engine.snapshot();
    assert_eq!(
        snapshot.state.timer.phase(),
        Phase::Running,
        "unexpected pause: {:?}",
        snapshot.state.timer.pause_reason()
    );
    assert_eq!(snapshot.state.timer.remaining_ms(), 1_493_000);
    assert_eq!(
        snapshot.state.timer.session().unwrap().time_for_task(task),
        7_000
    );
}

#[test]
fn adjusting_the_calendar_clock_does_not_pause_or_change_elapsed_focus() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.tick(at(1), None).unwrap();
    engine
        .tick(
            Stamp {
                continuous_ms: Some(2_000),
                monotonic_ms: 2_000,
                unix_ms: at(3602).unix_ms,
            },
            None,
        )
        .unwrap();
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.state.timer.phase(), Phase::Running);
    assert_eq!(snapshot.state.timer.remaining_ms(), 1_498_000);
}

fn editor() -> Option<PlatformSample> {
    Some(PlatformSample {
        activity: Activity::App {
            name: "Editor".into(),
            title: None,
        },
        locked: Some(false),
        capabilities: Capabilities::default(),
    })
}

#[test]
fn delayed_observations_keep_focus_time_without_inventing_application_usage() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.tick(at(0), editor()).unwrap();
    engine.tick(at(1), editor()).unwrap();
    engine.tick(at(7), editor()).unwrap();
    engine.tick(at(8), editor()).unwrap();
    engine.dispatch(Command::Finish, at(8)).unwrap();
    let snapshot = engine.snapshot();
    let session = &snapshot.history[0];
    assert_eq!(session.duration_ms, 8_000);
    assert_eq!(
        session
            .activities
            .iter()
            .filter(|a| matches!(a.activity, Activity::App { .. }))
            .map(|a| a.duration_ms)
            .sum::<u64>(),
        2_000
    );
    assert_eq!(
        session
            .activities
            .iter()
            .filter(|a| matches!(a.activity, Activity::Unknown(_)))
            .map(|a| a.duration_ms)
            .sum::<u64>(),
        6_000
    );
    assert_eq!(
        snapshot
            .usage
            .iter()
            .chain(snapshot.current_usage.iter())
            .map(|a| a.duration_ms)
            .sum::<u64>(),
        2_000
    );
}

#[test]
fn missed_sleep_pauses_focus_and_never_bridges_application_usage() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.tick(at(0), editor()).unwrap();
    engine.tick(at(1), editor()).unwrap();
    let woke = Stamp {
        monotonic_ms: 2_000,
        continuous_ms: Some(600_000),
        unix_ms: at(600).unix_ms,
    };
    engine.tick(woke, editor()).unwrap();
    engine
        .tick(
            Stamp {
                monotonic_ms: 3_000,
                continuous_ms: Some(601_000),
                unix_ms: at(601).unix_ms,
            },
            editor(),
        )
        .unwrap();
    let snapshot = engine.snapshot();
    assert_eq!(snapshot.state.timer.phase(), Phase::Paused);
    assert_eq!(snapshot.state.timer.remaining_ms(), 1_499_000);
    assert_eq!(
        snapshot
            .usage
            .iter()
            .chain(snapshot.current_usage.iter())
            .map(|a| (a.started_at_ms, a.duration_ms))
            .collect::<Vec<_>>(),
        [(at(0).unix_ms, 1_000), (woke.unix_ms, 1_000)]
    );
}
