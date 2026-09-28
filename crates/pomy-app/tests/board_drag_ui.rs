use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Command, Engine, UiState};
use pomy_core::{ColumnRole, Stamp};

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 0,
};

fn board_harness(
    path: &std::path::Path,
    tasks: &[(&str, ColumnRole)],
) -> Harness<'static, (UiState, Engine)> {
    let mut engine = Engine::open(path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    for (title, role) in tasks {
        let column = engine
            .snapshot()
            .state
            .boards
            .role_column(board, *role)
            .unwrap();
        engine
            .dispatch(
                Command::AddTaskToColumn {
                    column,
                    title: (*title).into(),
                },
                NOW,
            )
            .unwrap();
    }
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    harness
}

fn begin_drag(harness: &mut Harness<'_, (UiState, Engine)>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.run();
    harness.drag_at(from);
    harness.run();
    harness.hover_at(from + egui::vec2(12.0, 0.0));
    harness.run();
    harness.hover_at(to);
    harness.run();
}

fn release(harness: &mut Harness<'_, (UiState, Engine)>, at: egui::Pos2) {
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

#[test]
fn dragging_the_card_body_into_an_empty_column_moves_and_saves_the_task_on_release() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = board_harness(&path, &[("Write notes", ColumnRole::Todo)]);
    let state = harness.state().1.snapshot().state;
    let id = state.boards.tasks.values().next().unwrap().id;
    let board = state.boards.boards[0].id;
    let destination = state
        .boards
        .role_column(board, ColumnRole::InProgress)
        .unwrap();
    let source = harness.get_by_label("25 min estimate").rect().center();
    let target = harness.get_by_label("One task at a time.").rect().center();
    begin_drag(&mut harness, source, target);
    assert_ne!(
        harness
            .state()
            .1
            .snapshot()
            .state
            .boards
            .task(id)
            .unwrap()
            .column_id,
        destination,
        "Dragging must not move the task until release"
    );
    release(&mut harness, target);
    let saved = Engine::open(&path).unwrap().snapshot().state;
    assert_eq!(
        saved
            .boards
            .tasks_in(destination)
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["Write notes"],
        "The whole card body should be draggable into an empty lane"
    );
    assert_eq!(saved.boards.tasks.len(), 1);
}

#[test]
fn dropping_on_the_lower_half_of_a_card_places_the_task_after_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = board_harness(
        &path,
        &[
            ("First", ColumnRole::Todo),
            ("Second", ColumnRole::Todo),
            ("Third", ColumnRole::Todo),
            ("Current", ColumnRole::InProgress),
        ],
    );
    let state = harness.state().1.snapshot().state;
    let board = state.boards.boards[0].id;
    let todo = state.boards.role_column(board, ColumnRole::Todo).unwrap();
    let progress = state
        .boards
        .role_column(board, ColumnRole::InProgress)
        .unwrap();
    let source = harness.get_by_label("First").rect().center();
    let target = harness
        .get_all_by_label("Edit")
        .nth(2)
        .unwrap()
        .rect()
        .center();
    begin_drag(&mut harness, source, target);
    release(&mut harness, target);
    let saved = Engine::open(&path).unwrap().snapshot().state;
    assert_eq!(
        saved
            .boards
            .tasks_in(todo)
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["Second", "Third", "First"],
        "Dropping below a card's midpoint must insert after it"
    );
    // The same placement rule applies when moving to a populated neighboring lane.
    let source = harness.get_by_label("First").rect().center();
    let target = harness
        .get_all_by_label("Edit")
        .nth(3)
        .unwrap()
        .rect()
        .center();
    begin_drag(&mut harness, source, target);
    release(&mut harness, target);
    let saved = Engine::open(&path).unwrap().snapshot().state;
    assert_eq!(
        saved
            .boards
            .tasks_in(progress)
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["Current", "First"]
    );
}

#[test]
fn escape_and_dropping_outside_the_lanes_leave_the_board_unchanged() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = board_harness(&path, &[("Keep here", ColumnRole::Todo)]);
    let before = serde_json::to_value(harness.state().1.snapshot().state.boards).unwrap();
    for escape in [true, false] {
        let source = harness.get_by_label("25 min estimate").rect().center();
        let target = if escape {
            harness.get_by_label("One task at a time.").rect().center()
        } else {
            egui::pos2(12.0, 600.0)
        };
        begin_drag(&mut harness, source, target);
        if escape {
            harness.key_press(egui::Key::Escape);
            harness.run();
            // Keep moving while held: a cancelled drag must not start again.
            harness.hover_at(target + egui::vec2(10.0, 0.0));
            harness.run();
        }
        release(&mut harness, target);
        assert_eq!(
            serde_json::to_value(Engine::open(&path).unwrap().snapshot().state.boards).unwrap(),
            before
        );
    }
}

#[test]
fn dropping_in_the_gap_between_cards_inserts_there_instead_of_appending() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = board_harness(
        &path,
        &[
            ("First", ColumnRole::Todo),
            ("Second", ColumnRole::Todo),
            ("Third", ColumnRole::Todo),
        ],
    );
    let state = harness.state().1.snapshot().state;
    let todo = state
        .boards
        .role_column(state.boards.boards[0].id, ColumnRole::Todo)
        .unwrap();
    let source = harness.get_by_label("Third").rect().center();
    let second = harness.get_by_label("Second").rect();
    let target = egui::pos2(second.center().x, second.top() - 18.0);
    begin_drag(&mut harness, source, target);
    release(&mut harness, target);
    let saved = Engine::open(&path).unwrap().snapshot().state;
    assert_eq!(
        saved
            .boards
            .tasks_in(todo)
            .iter()
            .map(|t| t.title.as_str())
            .collect::<Vec<_>>(),
        ["First", "Third", "Second"]
    );
}
