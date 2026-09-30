use pomy::{Command, Engine};
use pomy_core::{Activity, Phase, Preferences, Stamp, UsageInterval};
use pomy_platform::{Capabilities, PlatformSample};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: seconds * 1000,
        unix_ms: 100_000 + seconds as i64 * 1000,
    }
}

fn app(name: &str) -> Option<PlatformSample> {
    Some(PlatformSample {
        activity: Activity::App {
            name: name.into(),
            title: Some("Private title".into()),
        },
        locked: Some(false),
        capabilities: Capabilities::default(),
    })
}

fn usage(engine: &Engine) -> Vec<UsageInterval> {
    let snapshot = engine.snapshot();
    snapshot
        .usage
        .iter()
        .chain(snapshot.current_usage.iter())
        .cloned()
        .collect()
}

#[test]
fn application_usage_is_recorded_without_starting_a_timer_and_survives_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    engine.tick(at(0), app("Editor")).unwrap();
    engine.tick(at(1), app("Editor")).unwrap();
    engine.tick(at(2), app("Browser")).unwrap();
    engine.dispatch(Command::Pause, at(3)).unwrap();
    let recorded = usage(&engine);
    assert_eq!(recorded.len(), 2);
    assert_eq!(
        recorded[0].activity,
        Activity::App {
            name: "Editor".into(),
            title: None
        }
    );
    assert_eq!(recorded[0].duration_ms, 2000);
    assert_eq!(recorded[1].duration_ms, 1000);
    assert!(recorded.iter().all(|row| row.target.is_none()));
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Ready);
    assert!(engine.snapshot().history.is_empty());
    drop(engine);
    let mut reopened = Engine::open(&path).unwrap();
    assert_eq!(usage(&reopened), recorded);
    reopened.tick(at(60), app("Browser")).unwrap();
    assert_eq!(
        usage(&reopened),
        recorded,
        "Time with Pomy closed must not be invented"
    );
}

#[test]
fn usage_attaches_only_to_the_running_focus_task_and_splits_on_task_changes() {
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
    engine
        .dispatch(Command::AddBoard("Work".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "First".into(),
            },
            at(0),
        )
        .unwrap();
    let first = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Second".into(),
            },
            at(0),
        )
        .unwrap();
    let second = *engine
        .snapshot()
        .state
        .boards
        .tasks
        .keys()
        .find(|id| **id != first)
        .unwrap();
    engine.tick(at(0), app("Editor")).unwrap();
    engine.dispatch(Command::FocusTask(first), at(1)).unwrap();
    engine.dispatch(Command::Start, at(1)).unwrap();
    engine.tick(at(2), app("Editor")).unwrap();
    engine.dispatch(Command::FocusTask(second), at(3)).unwrap();
    engine.tick(at(4), app("Editor")).unwrap();
    engine.dispatch(Command::Pause, at(5)).unwrap();
    engine.tick(at(6), app("Editor")).unwrap();
    engine.dispatch(Command::Finish, at(7)).unwrap();
    engine
        .dispatch(Command::Mode(pomy_core::Mode::ShortBreak), at(7))
        .unwrap();
    engine.dispatch(Command::Start, at(7)).unwrap();
    engine.tick(at(8), app("Editor")).unwrap();
    engine.dispatch(Command::Finish, at(9)).unwrap();
    let rows: Vec<_> = usage(&engine)
        .iter()
        .map(|row| (row.target.as_ref().and_then(|t| t.task_id), row.duration_ms))
        .collect();
    assert_eq!(
        rows,
        [
            (None, 1000),
            (Some(first), 2000),
            (Some(second), 2000),
            (None, 4000)
        ]
    );
    let focus = engine
        .snapshot()
        .history
        .iter()
        .find(|s| s.mode == pomy_core::Mode::Focus)
        .unwrap()
        .clone();
    assert_eq!(
        focus.duration_ms, 4000,
        "Background usage must not add focus time"
    );
    assert_eq!(focus.time_for_task(first), 2000);
    assert_eq!(focus.time_for_task(second), 2000);
}

#[test]
fn application_usage_exports_the_selected_range_including_unassigned_time() {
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
    engine.tick(at(0), app("=Editor")).unwrap();
    engine.tick(at(1), app("=Editor")).unwrap();
    engine.tick(at(2), app("Browser")).unwrap();
    let path = directory.path().join("usage.csv");
    engine
        .dispatch(
            Command::ExportUsageCsv {
                path: path.clone(),
                query: pomy_core::HistoryQuery {
                    start_ms: at(1).unix_ms,
                    end_ms: at(3).unix_ms,
                    ..Default::default()
                },
            },
            at(3),
        )
        .unwrap();
    let mut reader = csv::Reader::from_path(path).unwrap();
    assert_eq!(
        reader.headers().unwrap().iter().collect::<Vec<_>>(),
        [
            "usage_id",
            "interval_start_utc",
            "board",
            "task",
            "application",
            "title",
            "duration_ms",
            "activity_kind",
            "class",
            "tags"
        ]
    );
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        &rows[0][4], "'=Editor",
        "Spreadsheet formula-like names must be escaped"
    );
    assert_eq!(&rows[0][3], "");
    assert_eq!(&rows[0][5], "");
    assert_eq!(&rows[0][6], "1000");
    assert_eq!(&rows[1][4], "Browser");
    assert_eq!(&rows[1][6], "1000");
}

#[test]
fn filtered_usage_export_resolves_current_labels_and_preserves_title_privacy() {
    use pomy_core::{ActivityLabelFilter, ApplicationLabels, UsageAssignment, UsageQuery};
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
    engine.tick(at(0), app("Editor")).unwrap();
    engine.tick(at(2), app("Browser")).unwrap();
    engine.tick(at(3), app("Editor")).unwrap();
    let path = directory.path().join("filtered.csv");
    // Labels set after recording must apply retroactively, including live usage.
    engine
        .dispatch(
            Command::SetApplicationLabels {
                application: "Editor".into(),
                labels: ApplicationLabels::new("=Work", vec!["@Rust".into()]).unwrap(),
            },
            at(4),
        )
        .unwrap();
    let query = UsageQuery {
        history: pomy_core::HistoryQuery {
            start_ms: at(1).unix_ms,
            end_ms: at(4).unix_ms,
            ..Default::default()
        },
        search: "editor".into(),
        class: ActivityLabelFilter::Named("=work".into()),
        tag: ActivityLabelFilter::Named("@rust".into()),
        assignment: UsageAssignment::Unassigned,
    };
    engine
        .dispatch(
            Command::ExportFilteredUsageCsv {
                path: path.clone(),
                query: query.clone(),
            },
            at(4),
        )
        .unwrap();
    let mut reader = csv::Reader::from_path(&path).unwrap();
    let rows = reader.records().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(&rows[0][1], "1970-01-01T00:01:41+00:00");
    assert_eq!(&rows[1][1], "1970-01-01T00:01:43+00:00");
    for row in &rows {
        assert_eq!(&row[4], "Editor");
        assert_eq!(
            &row[5], "",
            "Labels must not enable window-title collection"
        );
        assert_eq!(&row[6], "1000");
        assert_eq!(&row[8], "'=Work");
        assert_eq!(&row[9], "'@Rust");
    }
    drop(reader);
    engine
        .dispatch(
            Command::SetApplicationLabels {
                application: "Editor".into(),
                labels: ApplicationLabels::default(),
            },
            at(4),
        )
        .unwrap();
    engine
        .dispatch(
            Command::ExportFilteredUsageCsv {
                path: path.clone(),
                query,
            },
            at(4),
        )
        .unwrap();
    assert_eq!(csv::Reader::from_path(path).unwrap().records().count(), 0);
}

#[test]
fn disabling_recording_and_changing_title_consent_apply_between_samples() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut prefs = Preferences {
        capture_activity: true,
        capture_titles: true,
        ..Default::default()
    };
    engine
        .dispatch(Command::Preferences(prefs.clone()), at(0))
        .unwrap();
    engine.tick(at(0), app("Editor")).unwrap();
    engine.tick(at(1), app("Editor")).unwrap();
    prefs.capture_activity = false;
    engine
        .dispatch(Command::Preferences(prefs.clone()), at(2))
        .unwrap();
    engine.tick(at(3), app("Disabled app")).unwrap();
    assert_eq!(
        usage(&engine).iter().map(|r| r.duration_ms).sum::<u64>(),
        2000,
        "Turning recording off must close the old sample immediately"
    );
    prefs.capture_activity = true;
    prefs.capture_titles = false;
    engine
        .dispatch(Command::Preferences(prefs.clone()), at(4))
        .unwrap();
    engine.tick(at(4), app("Editor")).unwrap();
    engine.tick(at(5), app("Editor")).unwrap();
    prefs.excluded_apps.push("Editor".into());
    engine.dispatch(Command::Preferences(prefs), at(5)).unwrap();
    engine.tick(at(6), app("Editor")).unwrap();
    engine.dispatch(Command::Pause, at(7)).unwrap();
    let rows = usage(&engine);
    assert_eq!(rows[0].duration_ms, 2000);
    assert_eq!(rows[1].started_at_ms, at(4).unix_ms);
    assert_eq!(rows[1].duration_ms, 1000);
    assert_eq!(
        rows[1].activity,
        Activity::App {
            name: "Editor".into(),
            title: None
        }
    );
    assert!(matches!(rows[2].activity, Activity::Unknown(_)));
    assert_eq!(rows[2].duration_ms, 1000);
    assert!(
        rows.iter()
            .all(|r| !matches!(&r.activity, Activity::App{name,..} if name == "Disabled app"))
    );
}

#[test]
fn usage_never_bridges_a_sleep_gap_or_records_apps_while_locked() {
    use pomy_platform::DesktopEvent;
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
    engine.tick(at(0), app("Editor")).unwrap();
    engine.tick(at(1), app("Editor")).unwrap();
    engine.tick(at(10), app("Editor")).unwrap();
    engine.tick(at(11), app("Editor")).unwrap();
    engine
        .dispatch(
            Command::DesktopEvent(DesktopEvent::Pause(pomy_core::PauseReason::Sleeping)),
            at(12),
        )
        .unwrap();
    engine.tick(at(13), app("Editor")).unwrap();
    engine
        .dispatch(
            Command::DesktopEvent(DesktopEvent::LockChanged(Some(true))),
            at(14),
        )
        .unwrap();
    engine
        .tick(at(15), app("Locked app must not be recorded"))
        .unwrap();
    engine
        .dispatch(
            Command::DesktopEvent(DesktopEvent::LockChanged(Some(false))),
            at(16),
        )
        .unwrap();
    engine.tick(at(16), app("Editor")).unwrap();
    engine.tick(at(17), app("Editor")).unwrap();
    engine.dispatch(Command::Pause, at(17)).unwrap();
    let rows = usage(&engine);
    assert_eq!(
        rows.iter()
            .map(|r| (r.started_at_ms, r.duration_ms))
            .collect::<Vec<_>>(),
        [
            (at(0).unix_ms, 1000),
            (at(10).unix_ms, 2000),
            (at(13).unix_ms, 1000),
            (at(16).unix_ms, 1000)
        ]
    );
    assert!(
        rows.iter()
            .all(|r| matches!(&r.activity, Activity::App { name, .. } if name == "Editor"))
    );
}

#[test]
fn failed_usage_checkpoints_retry_without_losing_or_duplicating_recorded_time() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(
            Command::Preferences(Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            at(0),
        )
        .unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("CREATE TRIGGER refuse_usage BEFORE INSERT ON app_usage BEGIN SELECT RAISE(ABORT, 'usage storage failure'); END;").unwrap();
    for second in 0..5 {
        engine.tick(at(second), app("Editor")).unwrap();
    }
    assert!(engine.tick(at(5), app("Editor")).is_err());
    assert!(engine.snapshot().error.is_some());
    assert!(
        pomy_storage::Store::open(&path)
            .unwrap()
            .usage()
            .unwrap()
            .is_empty()
    );
    engine.tick(at(6), app("Unsaved app")).unwrap();
    assert_eq!(
        usage(&engine).iter().map(|r| r.duration_ms).sum::<u64>(),
        5000
    );
    connection
        .execute_batch("DROP TRIGGER refuse_usage;")
        .unwrap();
    engine.dispatch(Command::RetrySave, at(7)).unwrap();
    engine.dispatch(Command::RetrySave, at(8)).unwrap();
    assert!(engine.snapshot().error.is_none());
    engine.tick(at(9), app("Editor")).unwrap();
    engine.tick(at(10), app("Editor")).unwrap();
    engine.dispatch(Command::Pause, at(10)).unwrap();
    let rows = usage(&Engine::open(&path).unwrap());
    assert_eq!(
        rows.iter().map(|r| r.duration_ms).collect::<Vec<_>>(),
        [5000, 1000]
    );
}

#[test]
fn restoring_a_backup_preserves_live_usage_in_the_safety_copy_and_resets_tracking() {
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
    let backup = directory.path().join("empty.json");
    engine
        .dispatch(Command::ExportBackup(backup.clone()), at(0))
        .unwrap();
    engine.tick(at(0), app("Before restore")).unwrap();
    engine.tick(at(1), app("Before restore")).unwrap();
    engine
        .dispatch(Command::RestoreBackup(backup), at(2))
        .unwrap();
    let notice = engine.snapshot().notice.unwrap();
    let previous = notice.split("Previous data saved to ").nth(1).unwrap();
    let safety_copy: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(previous).unwrap()).unwrap();
    assert_eq!(
        safety_copy["usage"][0]["duration_ms"], 2000,
        "The pre-restore copy must include the latest observations"
    );
    assert!(usage(&engine).is_empty());
    engine.tick(at(3), app("After restore")).unwrap();
    engine.tick(at(4), app("After restore")).unwrap();
    engine.dispatch(Command::Pause, at(4)).unwrap();
    assert_eq!(
        usage(&engine)
            .iter()
            .map(|r| r.duration_ms)
            .collect::<Vec<_>>(),
        [1000]
    );
    engine.dispatch(Command::DeleteHistory, at(4)).unwrap();
    engine.tick(at(5), app("After delete")).unwrap();
    engine.tick(at(6), app("After delete")).unwrap();
    engine.dispatch(Command::Pause, at(6)).unwrap();
    let rows = usage(&engine);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].started_at_ms, at(5).unix_ms);
    assert_eq!(rows[0].duration_ms, 1000);
}

#[test]
fn a_tick_crossing_focus_expiry_attaches_only_the_time_before_the_deadline() {
    for auto_start in [false, true] {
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
        engine
            .dispatch(
                Command::ConfigureTimer(pomy_core::TimerSettings {
                    focus_minutes: 1,
                    auto_start,
                    ..Default::default()
                }),
                at(0),
            )
            .unwrap();
        engine
            .dispatch(Command::AddBoard("Work".into()), at(0))
            .unwrap();
        let board = engine.snapshot().state.boards.boards[0].id;
        engine
            .dispatch(
                Command::AddTask {
                    board,
                    title: "Finish".into(),
                },
                at(0),
            )
            .unwrap();
        let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
        engine.dispatch(Command::FocusTask(task), at(0)).unwrap();
        engine.dispatch(Command::Start, at(0)).unwrap();
        for second in 0..60 {
            engine.tick(at(second), app("Editor")).unwrap();
        }
        engine.tick(at(61), app("Editor")).unwrap();
        engine.dispatch(Command::Pause, at(61)).unwrap();
        let rows = usage(&engine);
        assert_eq!(
            rows.iter()
                .map(|row| (
                    row.target.as_ref().and_then(|target| target.task_id),
                    row.duration_ms
                ))
                .collect::<Vec<_>>(),
            [(Some(task), 60_000), (None, 1000)]
        );
        assert_eq!(engine.snapshot().history[0].duration_ms, 60_000);
    }
}
