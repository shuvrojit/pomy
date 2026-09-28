use eframe::egui;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use pomy::{Command, Engine, UiState};
use pomy_core::{Mode, SessionOutcome, Stamp};

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 1_790_000_000_000,
};

fn app(path: &std::path::Path) -> Harness<'static, (UiState, Engine)> {
    app_with_task(path, "Outline proposal", egui::vec2(900.0, 680.0), NOW)
}

fn app_with_task(
    path: &std::path::Path,
    title: &str,
    size: egui::Vec2,
    now: Stamp,
) -> Harness<'static, (UiState, Engine)> {
    let mut engine = Engine::open(path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), now)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: title.into(),
            },
            now,
        )
        .unwrap();
    Harness::builder().with_size(size).build_ui_state(
        move |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                let _ = state.1.dispatch(command, now);
            }
        },
        (UiState::default(), engine),
    )
}

fn replace<S>(harness: &mut Harness<'_, S>, label: &str, value: &str) {
    harness.get_by_label(label).click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text(value.into()));
    harness.run();
}

#[test]
fn a_task_can_receive_a_manual_time_session_without_changing_the_timer() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    harness.get_by_label("Boards").click();
    harness.run();
    let before = harness.state().1.snapshot().state.timer;

    harness
        .get_all_by_label("Add time")
        .last()
        .expect("the task card exposes Add time")
        .click();
    harness.run();
    harness.get_by_label("Add time to task");
    assert_eq!(
        harness
            .get_by_label("Duration (minutes)")
            .value()
            .as_deref(),
        Some("25")
    );

    // A past date keeps this example independent of the machine's current clock.
    replace(&mut harness, "Date (YYYY-MM-DD)", "2020-04-05");
    replace(&mut harness, "Start time (HH:MM)", "12:00");
    replace(&mut harness, "Duration (minutes)", "30");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    harness.run();

    assert!(harness.query_by_label("Date (YYYY-MM-DD)").is_none());
    let saved = Engine::open(&path).unwrap().snapshot();
    assert_eq!(saved.history.len(), 1);
    let task = saved.state.boards.tasks.values().next().unwrap();
    let session = &saved.history[0];
    assert_eq!(session.outcome, SessionOutcome::Manual);
    assert_eq!(session.mode, Mode::Focus);
    assert_eq!(session.time_for_task(task.id), 30 * 60 * 1000);
    assert!(session.activities.is_empty());
    assert_eq!(saved.state.timer.phase(), before.phase());
}

#[test]
fn invalid_fields_stay_visible_until_the_entry_is_corrected() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.get_by_label("Boards").click();
    harness.run();
    harness
        .get_all_by_label("Add time")
        .last()
        .expect("the task card exposes Add time")
        .click();
    harness.run();

    replace(&mut harness, "Date (YYYY-MM-DD)", "2026-02-31");
    harness.get_by_label("Enter a valid date in YYYY-MM-DD format.");
    assert!(
        harness
            .get_by_label("Save time")
            .accesskit_node()
            .is_disabled()
    );
    replace(&mut harness, "Date (YYYY-MM-DD)", "2020-04-05");
    replace(&mut harness, "Start time (HH:MM)", "12:00");
    replace(&mut harness, "Duration (minutes)", "0");
    harness.get_by_label("Duration must be between 1 and 1440 minutes.");
    assert!(
        harness
            .get_by_label("Save time")
            .accesskit_node()
            .is_disabled()
    );

    replace(&mut harness, "Duration (minutes)", "40");
    harness.get_by_label("Save time").click();
    harness.run();
    assert!(harness.query_by_label("Date (YYYY-MM-DD)").is_none());
    assert_eq!(
        harness.state().1.snapshot().history[0].duration_ms,
        40 * 60 * 1000
    );
}

#[test]
fn cancel_discards_the_draft_and_backdrop_click_keeps_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.get_by_label("Boards").click();
    harness.run();
    harness
        .get_all_by_label("Add time")
        .last()
        .expect("the task card exposes Add time")
        .click();
    harness.run();
    replace(&mut harness, "Date (YYYY-MM-DD)", "2020-04-05");

    harness.event(egui::Event::PointerMoved(egui::pos2(12.0, 12.0)));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(12.0, 12.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert_eq!(
        harness.get_by_label("Date (YYYY-MM-DD)").value().as_deref(),
        Some("2020-04-05")
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Date (YYYY-MM-DD)").is_none());
    assert!(harness.state().1.snapshot().history.is_empty());
}

#[test]
fn a_storage_failure_keeps_the_entry_available_for_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture
        .execute_batch("CREATE TRIGGER refuse_manual_time BEFORE INSERT ON sessions BEGIN SELECT RAISE(ABORT, 'fixture storage failure'); END;")
        .unwrap();
    harness.get_by_label("Boards").click();
    harness.run();
    harness
        .get_all_by_label("Add time")
        .last()
        .expect("the task card exposes Add time")
        .click();
    harness.run();
    replace(&mut harness, "Date (YYYY-MM-DD)", "2020-04-05");
    replace(&mut harness, "Start time (HH:MM)", "12:00");
    replace(&mut harness, "Duration (minutes)", "35");
    harness.get_by_label("Save time").click();
    harness.run();
    assert!(harness.state().1.snapshot().error.is_some());
    harness.get_by_label("Time not saved");
    assert!(harness.query_by_label("Date (YYYY-MM-DD)").is_some());
    assert!(harness.get_by_label("Retry save").rect().max.y <= 680.0);

    fixture
        .execute_batch("DROP TRIGGER refuse_manual_time;")
        .unwrap();
    harness.get_by_label("Retry save").click();
    harness.run();
    assert!(harness.query_by_label("Date (YYYY-MM-DD)").is_none());
    let saved = Engine::open(&path).unwrap().snapshot();
    assert_eq!(saved.history.len(), 1);
    assert_eq!(saved.history[0].duration_ms, 35 * 60 * 1000);
}

#[test]
fn archiving_a_task_after_submit_does_not_leave_a_rejected_entry_waiting() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Outline proposal".into(),
            },
            NOW,
        )
        .unwrap();
    let task_id = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 680.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, Vec<Command>, bool)| {
                if state.3 {
                    for command in std::mem::take(&mut state.2) {
                        let _ = state.1.dispatch(command, NOW);
                    }
                }
                state.2.extend(state.0.show(ui, &state.1.snapshot()));
            },
            (UiState::default(), engine, Vec::new(), false),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    harness
        .get_all_by_label("Add time")
        .last()
        .expect("the task card exposes Add time")
        .click();
    harness.run();
    replace(&mut harness, "Date (YYYY-MM-DD)", "2020-04-05");
    replace(&mut harness, "Start time (HH:MM)", "12:00");
    harness.get_by_label("Save time").click();
    harness.run();

    assert!(
        harness
            .state()
            .2
            .iter()
            .any(|command| matches!(command, Command::AddManualTime { .. }))
    );
    // The UI command is held while the task becomes archived, then dispatched through Engine.
    harness
        .state_mut()
        .1
        .dispatch(
            Command::ArchiveTask {
                id: task_id,
                archived: true,
            },
            NOW,
        )
        .unwrap();
    harness.state_mut().3 = true;
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().notice.as_deref(),
        Some("Restore this task and its board before adding time")
    );
    assert!(
        harness
            .query_all_by_label("Restore this task and its board before adding time")
            .next()
            .is_some()
    );

    assert!(
        harness
            .get_by_label("Save time")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        !harness
            .get_by_label("Cancel")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        !harness
            .get_by_label("Date (YYYY-MM-DD)")
            .accesskit_node()
            .is_disabled(),
        "the modal should leave Saving state when its task becomes unavailable"
    );
}

#[test]
fn long_task_title_and_storage_error_keep_retry_in_view_at_minimum_window_size() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let long_title = "A very long project title ".repeat(40);
    let mut harness = app_with_task(&path, &long_title, egui::vec2(900.0, 1400.0), NOW);
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_all_by_label("Add time").last().unwrap().click();
    harness.run();
    harness.get_by_label("Add time to task");

    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_manual_time BEFORE INSERT ON sessions BEGIN SELECT RAISE(ABORT, 'fixture storage failure'); END;").unwrap();
    let task_id = *harness
        .state()
        .1
        .snapshot()
        .state
        .boards
        .tasks
        .keys()
        .next()
        .unwrap();
    assert!(
        harness
            .state_mut()
            .1
            .dispatch(
                Command::AddManualTime {
                    id: uuid::Uuid::new_v4(),
                    task_id,
                    started_at_ms: 1_000_000,
                    duration_minutes: 25,
                },
                NOW
            )
            .is_err()
    );
    harness.set_size(egui::vec2(760.0, 560.0));
    harness.run();

    let retry = harness.get_by_label("Retry save");
    assert!(retry.rect().min.y >= 0.0 && retry.rect().max.y <= 560.0);
    assert!(
        harness.get_by_label("Close").rect().max.y <= 560.0,
        "the footer stays within the minimum window height"
    );
    drop(fixture);
}
