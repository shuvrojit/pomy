use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Command, Engine, UiState};
use pomy_core::{ColumnRole, Phase, Stamp};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: seconds * 1_000,
        unix_ms: 1_000_000 + seconds as i64 * 1_000,
    }
}

#[test]
fn timer_task_picker_searches_active_tasks_and_switches_recorded_focus() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    for title in [
        "Write brief",
        "Review brief",
        "Old brief",
        "Completed brief",
    ] {
        engine
            .dispatch(
                Command::AddTask {
                    board,
                    title: title.into(),
                },
                at(0),
            )
            .unwrap();
    }
    let book = engine.snapshot().state.boards;
    let task_id = |title: &str| book.tasks.values().find(|t| t.title == title).unwrap().id;
    let write = task_id("Write brief");
    let review = task_id("Review brief");
    engine
        .dispatch(
            Command::ArchiveTask {
                id: task_id("Old brief"),
                archived: true,
            },
            at(0),
        )
        .unwrap();
    engine
        .dispatch(
            Command::MoveTask {
                id: task_id("Completed brief"),
                column: book.role_column(board, ColumnRole::Done).unwrap(),
                position: 0,
            },
            at(0),
        )
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, Stamp)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, state.2).unwrap();
                }
            },
            (UiState::default(), engine, at(0)),
        );
    assert!(
        harness.query_by_label("Focus task").is_some(),
        "Timer needs a task picker on the page"
    );
    harness.get_by_label("Focus task").click();
    harness.run();
    assert!(harness.query_by_label("Old brief · Work").is_none());
    assert!(harness.query_by_label("Completed brief · Work").is_none());
    harness.get_by_label("Search tasks").click();
    harness.run();
    harness.get_by_label("Search tasks").type_text("write");
    harness.run();
    assert!(harness.query_by_label("Review brief · Work").is_none());
    harness.get_by_label("Write brief · Work").click();
    harness.run();
    harness.get_by_label("Focus now");
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Ready
    );
    harness.get_by_label("Focus now").click();
    harness.run();
    harness.state_mut().2 = at(5);
    harness.get_by_label("Focus task").click();
    harness.run();
    harness.get_by_label("Review brief · Work").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Running
    );
    harness.state_mut().2 = at(8);
    harness.get_by_label("Finish early").scroll_to_me();
    harness.run();
    harness.get_by_label("Finish early").click();
    harness.run();
    let saved = Engine::open(&path).unwrap().snapshot();
    assert_eq!(saved.history.len(), 1);
    assert_eq!(saved.history[0].time_for_task(write), 5_000);
    assert_eq!(saved.history[0].time_for_task(review), 3_000);
}

#[test]
fn focus_now_starts_the_selected_task_and_preserves_ready_active_or_paused_breaks() {
    use pomy_core::Mode;
    for phase in [
        Phase::Ready,
        Phase::Running,
        Phase::Paused,
        Phase::Completed,
    ] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pomy.db");
        let mut engine = Engine::open(&path).unwrap();
        engine
            .dispatch(Command::AddBoard("Work".into()), at(0))
            .unwrap();
        let board = engine.snapshot().state.boards.boards[0].id;
        engine
            .dispatch(
                Command::AddTask {
                    board,
                    title: "Write brief".into(),
                },
                at(0),
            )
            .unwrap();
        engine
            .dispatch(Command::Mode(Mode::LongBreak), at(0))
            .unwrap();
        if phase != Phase::Ready {
            engine.dispatch(Command::Start, at(0)).unwrap();
            // Supply normal background ticks, rather than simulating an OS interruption.
            for second in 1..=if phase == Phase::Running { 8 } else { 5 } {
                engine.tick(at(second), None).unwrap();
            }
        }
        if phase == Phase::Paused {
            engine.dispatch(Command::Pause, at(5)).unwrap();
        }
        if phase == Phase::Completed {
            engine.dispatch(Command::Finish, at(5)).unwrap();
        }
        let mut harness = Harness::builder()
            .with_size(egui::vec2(760.0, 560.0))
            .build_ui_state(
                |ui, state: &mut (UiState, Engine)| {
                    for command in state.0.show(ui, &state.1.snapshot()) {
                        state.1.dispatch(command, at(8)).unwrap();
                    }
                },
                (UiState::default(), engine),
            );
        harness.get_by_label("Focus task").click();
        harness.run();
        harness.get_by_label("Write brief · Work").click();
        harness.run();
        let action = if matches!(phase, Phase::Running | Phase::Paused) {
            "Finish break & focus"
        } else {
            "Focus now"
        };
        assert!(
            harness.query_by_label(action).is_some(),
            "Need a direct focus action from {phase:?} break"
        );
        assert!(
            harness.get_by_label(action).rect().max.y <= 560.0,
            "The focus action must fit in the minimum window"
        );
        harness.get_by_label(action).click();
        harness.run();
        let snapshot = harness.state().1.snapshot();
        assert_eq!(snapshot.state.timer.mode(), Mode::Focus);
        assert_eq!(snapshot.state.timer.phase(), Phase::Running);
        assert_eq!(snapshot.state.timer.remaining_ms(), 25 * 60_000);
        assert!(
            snapshot
                .state
                .timer
                .selected_target()
                .unwrap()
                .task_id
                .is_some()
        );
        let saved = Engine::open(path).unwrap().snapshot();
        if phase == Phase::Ready {
            assert!(saved.history.is_empty());
        } else {
            assert_eq!(saved.history.len(), 1);
            assert_eq!(saved.history[0].mode, Mode::LongBreak);
            assert_eq!(
                saved.history[0].duration_ms,
                if phase == Phase::Running {
                    8_000
                } else {
                    5_000
                }
            );
        }
    }
}

#[test]
fn long_task_names_remain_selectable_in_a_narrow_timer_picker() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(Command::AddBoard("Website launch".into()), at(0))
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    let title = "Review keyboard and screen-reader accessibility across the onboarding, analytics, settings, and timer pages before launch";
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: title.into(),
            },
            at(0),
        )
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, at(0)).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Focus task").click();
    harness.run();
    let label = format!("{title} · Website launch");
    let task = harness.get_by_label(&label);
    assert!(
        task.rect().min.x >= 0.0 && task.rect().max.x <= 760.0,
        "Long task names must wrap inside the window"
    );
    task.click();
    harness.run();
    let state = harness.state().1.snapshot().state;
    let selected = state.timer.selected_target().unwrap().task_id.unwrap();
    assert_eq!(state.boards.task(selected).unwrap().title, title);
}

#[test]
fn keyboard_selection_returns_to_timer_controls_to_start_focus() {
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
                title: "Write brief".into(),
            },
            at(0),
        )
        .unwrap();
    engine
        .dispatch(Command::Mode(pomy_core::Mode::LongBreak), at(0))
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, at(0)).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Focus task").focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(
        harness.get_by_label("Search tasks").is_focused(),
        "Opening the picker should focus its search field"
    );
    harness.event(egui::Event::Text("brief".into()));
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(harness.get_by_label("Write brief · Work").is_focused());
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(
        harness.get_by_label("Focus now").is_focused(),
        "Choosing a task should return focus to the timer, rather than the sidebar"
    );
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.mode(),
        pomy_core::Mode::Focus
    );
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Running
    );
}
