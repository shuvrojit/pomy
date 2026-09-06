use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{Phase, Stamp};

#[test]
fn timer_buttons_start_and_pause_real_application_state() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state
                    .1
                    .dispatch(
                        command,
                        Stamp {
                            monotonic_ms: 0,
                            unix_ms: 100_000,
                        },
                    )
                    .unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Start focus").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Running
    );
    harness.get_by_label("Pause").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Paused
    );
    harness.get_by_label("Resume");
}

#[test]
fn user_can_create_a_board_task_and_focus_it_from_the_board() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state
                    .1
                    .dispatch(
                        command,
                        Stamp {
                            monotonic_ms: 0,
                            unix_ms: 100_000,
                        },
                    )
                    .unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Board name").focus();
    harness.get_by_label("Board name").type_text("Writing");
    harness.run();
    harness.get_by_label("Create board").click();
    harness.run();
    harness.get_by_label("Task title").focus();
    harness
        .get_by_label("Task title")
        .type_text("Write the opening");
    harness.run();
    harness.get_by_label("Add task").click();
    harness.run();
    harness.get_by_label("Focus").click();
    harness.run();
    let state = harness.state().1.snapshot().state;
    let id = state.timer.selected_target().unwrap().task_id.unwrap();
    assert_eq!(state.boards.task(id).unwrap().title, "Write the opening");
    assert_eq!(
        state
            .boards
            .tasks_in(
                state
                    .boards
                    .role_column(state.boards.boards[0].id, pomy_core::ColumnRole::InProgress)
                    .unwrap()
            )
            .len(),
        1
    );
}
