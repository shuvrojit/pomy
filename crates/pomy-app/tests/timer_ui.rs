use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Command, Engine, UiState};
use pomy_core::{ColumnRole, Phase, Stamp};

fn at(seconds: u64) -> Stamp {
    Stamp {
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
    harness.get_by_label("Start focus");
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Ready
    );
    harness.get_by_label("Start focus").click();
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
