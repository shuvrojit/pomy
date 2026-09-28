use eframe::egui;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use pomy::{Command, Engine, UiState};
use pomy_core::Stamp;

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 1_790_000_000_000,
};

fn app(path: &std::path::Path) -> Harness<'static, (UiState, Engine)> {
    let mut engine = Engine::open(path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    let _ = state.1.dispatch(command, NOW);
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    harness
}

#[test]
fn board_rename_opens_a_focused_dialog_and_reopens_with_the_saved_name() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    harness.get_by_label("Board options").click();
    harness.run();
    harness.get_by_label("Rename board").click();
    harness.run();
    assert!(harness.get_by_label("Board name").is_focused());
    assert_eq!(
        harness.get_by_label("Board name").value().as_deref(),
        Some("Work")
    );
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("  Studio  ".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(harness.query_by_label("Board name").is_none());
    assert_eq!(
        Engine::open(&path).unwrap().snapshot().state.boards.boards[0].name,
        "Studio"
    );
    harness.get_by_label("Board options").click();
    harness.run();
    harness.get_by_label("Rename board").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Board name").value().as_deref(),
        Some("Studio")
    );
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("Discard me".into()));
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.boards.boards[0].name,
        "Studio"
    );
}

#[test]
fn column_menu_explains_protection_and_adds_tasks_to_the_chosen_column() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    harness.get_by_label("Options for Todo").click();
    harness.run();
    harness.get_by_label("Default columns cannot be removed.");
    assert!(
        harness
            .get_by_label("Remove column")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        harness
            .get_by_label("Move column left")
            .accesskit_node()
            .is_disabled()
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Options for In Progress").click();
    harness.run();
    harness.get_by_label("Add task").click();
    harness.run();
    assert!(harness.get_by_label("Task title").is_focused());
    harness.event(egui::Event::Text("Review design".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    let snapshot = Engine::open(&path).unwrap().snapshot();
    let task = snapshot.state.boards.tasks.values().next().unwrap();
    assert_eq!(task.title, "Review design");
    let column = snapshot.state.boards.boards[0]
        .columns
        .iter()
        .find(|c| c.id == task.column_id)
        .unwrap();
    assert_eq!(column.name, "In Progress");
}

#[test]
fn column_naming_dialogs_validate_names_and_keep_the_default_role() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    harness.get_by_label("Options for Todo").click();
    harness.run();
    harness.get_by_label("Rename column").click();
    harness.run();
    assert!(harness.get_by_label("Column name").is_focused());
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("  ".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.get_by_label("Enter a name to continue.");
    assert!(
        harness
            .get_by_label("Save name")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Column name").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("Inbox".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    let snapshot = harness.state().1.snapshot();
    assert_eq!(snapshot.state.boards.boards[0].columns[0].name, "Inbox");
    assert_eq!(
        snapshot.state.boards.boards[0].columns[0].role,
        pomy_core::ColumnRole::Todo
    );
    harness.get_by_label("Board options").click();
    harness.run();
    harness.get_by_label("Add column").click();
    harness.run();
    assert!(harness.get_by_label("Column name").is_focused());
    assert!(
        harness
            .get_by_label("Create column")
            .accesskit_node()
            .is_disabled()
    );
    harness.event(egui::Event::Text("  Review  ".into()));
    harness.key_press(egui::Key::Enter);
    harness.run();
    let snapshot = Engine::open(&path).unwrap().snapshot();
    let columns = &snapshot.state.boards.boards[0].columns;
    assert_eq!(columns.len(), 4);
    assert_eq!(columns[3].name, "Review");
    assert_eq!(columns[3].role, pomy_core::ColumnRole::Custom);
}

#[test]
fn naming_dialogs_preserve_failed_writes_until_retry_succeeds() {
    for (menu, action, field, name) in [
        ("Board options", "Rename board", "Board name", "Studio"),
        ("Options for Todo", "Rename column", "Column name", "Inbox"),
        ("Board options", "Add column", "Column name", "Review"),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pomy.db");
        let mut harness = app(&path);
        harness.get_by_label(menu).click();
        harness.run();
        harness.get_by_label(action).click();
        harness.run();
        let fixture = rusqlite::Connection::open(&path).unwrap();
        fixture.execute_batch("CREATE TRIGGER refuse_name BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.event(egui::Event::Text(name.into()));
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert_eq!(harness.get_by_label(field).value().as_deref(), Some(name));
        harness.get_by_label("Name not saved");
        fixture.execute_batch("DROP TRIGGER refuse_name;").unwrap();
        harness.get_by_label("Retry name save").click();
        harness.run();
        assert!(harness.query_by_label(field).is_none());
        let saved = Engine::open(&path).unwrap().snapshot();
        let board = &saved.state.boards.boards[0];
        if action == "Rename board" {
            assert_eq!(board.name, name);
        } else {
            assert_eq!(board.columns.iter().filter(|c| c.name == name).count(), 1);
        }
        assert_eq!(
            board.columns.len(),
            if action == "Add column" { 4 } else { 3 }
        );
    }
}

#[test]
fn options_fit_both_themes_at_the_minimum_window_size() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.set_size(egui::vec2(760.0, 560.0));
    harness.run();
    for theme in ["Light theme", "Dark theme"] {
        harness.get_by_label(theme).click();
        harness.run();
        for (menu, actions) in [
            (
                "Board options",
                vec!["Rename board", "Add column", "Archive board"],
            ),
            (
                "Options for Todo",
                vec![
                    "Add task",
                    "Rename column",
                    "Move column left",
                    "Move column right",
                    "Remove column",
                ],
            ),
        ] {
            harness.get_by_label(menu).click();
            harness.run();
            for action in actions {
                let rect = harness.get_by_label(action).rect();
                assert!(
                    rect.min.x >= 0.0
                        && rect.max.x <= 760.0
                        && rect.min.y >= 0.0
                        && rect.max.y <= 560.0
                        && rect.height() >= 34.0,
                    "{action} must remain comfortably reachable: {rect:?}"
                );
            }
            harness.key_press(egui::Key::Escape);
            harness.run();
        }
        harness.get_by_label("Options for Todo").click();
        harness.run();
        harness.get_by_label("Rename column").click();
        harness.run();
        for label in ["Column name", "Save name", "Cancel", "Close name editor"] {
            let rect = harness.get_by_label(label).rect();
            assert!(
                rect.min.x >= 0.0
                    && rect.max.x <= 760.0
                    && rect.min.y >= 0.0
                    && rect.max.y <= 560.0,
                "{label} must fit the minimum window: {rect:?}"
            );
        }
        harness.key_press(egui::Key::Escape);
        harness.run();
    }
}

#[test]
fn menus_reorder_columns_and_only_remove_empty_custom_columns() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    harness.get_by_label("Options for Todo").click();
    harness.run();
    harness.get_by_label("Move column right").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.boards.boards[0]
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["In Progress", "Todo", "Done"]
    );
    let board = harness.state().1.snapshot().state.boards.boards[0].id;
    let todo = harness
        .state()
        .1
        .snapshot()
        .state
        .boards
        .role_column(board, pomy_core::ColumnRole::Todo)
        .unwrap();
    let engine = &mut harness.state_mut().1;
    engine
        .dispatch(
            Command::AddColumn {
                board,
                name: "Review".into(),
            },
            NOW,
        )
        .unwrap();
    let custom = engine.snapshot().state.boards.boards[0].columns[3].id;
    engine
        .dispatch(
            Command::ReorderColumn {
                board,
                id: custom,
                position: 0,
            },
            NOW,
        )
        .unwrap();
    engine
        .dispatch(
            Command::AddTaskToColumn {
                column: custom,
                title: "Archived work".into(),
            },
            NOW,
        )
        .unwrap();
    let task = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine
        .dispatch(
            Command::ArchiveTask {
                id: task,
                archived: true,
            },
            NOW,
        )
        .unwrap();
    harness.run();
    harness.get_by_label("Options for Review").click();
    harness.run();
    harness.get_by_label("Move all tasks out before removing.");
    assert!(
        harness
            .get_by_label("Remove column")
            .accesskit_node()
            .is_disabled()
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness
        .state_mut()
        .1
        .dispatch(
            Command::ArchiveTask {
                id: task,
                archived: false,
            },
            NOW,
        )
        .unwrap();
    harness
        .state_mut()
        .1
        .dispatch(
            Command::MoveTask {
                id: task,
                column: todo,
                position: 0,
            },
            NOW,
        )
        .unwrap();
    harness
        .state_mut()
        .1
        .dispatch(
            Command::ArchiveTask {
                id: task,
                archived: true,
            },
            NOW,
        )
        .unwrap();
    harness.run();
    harness.get_by_label("Options for Review").click();
    harness.run();
    harness.get_by_label("Remove column").click();
    harness.run();
    let saved = Engine::open(&path).unwrap().snapshot();
    assert_eq!(saved.state.boards.boards[0].columns.len(), 3);
    assert!(saved.state.boards.task(task).unwrap().archived);
    harness.get_by_label("Board options").click();
    harness.run();
    harness.get_by_label("Archive board").click();
    harness.run();
    assert!(Engine::open(&path).unwrap().snapshot().state.boards.boards[0].archived);
}
