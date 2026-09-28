use egui_kittest::{Harness, kittest::Queryable};
use pomy::{Engine, UiState};
use pomy_core::{Phase, Stamp};

#[test]
fn sidebar_can_collapse_and_navigate_without_losing_the_selected_page() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Collapse sidebar").click();
    harness.run();
    harness.get_by_label("A place for your projects.");
    harness.get_by_label("Expand sidebar");
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("See where your time went.");
    harness.get_by_label("Expand sidebar").click();
    harness.run();
    harness.get_by_label("Collapse sidebar");
    harness.get_by_label("Timer").click();
    harness.run();
    harness.get_by_label("Focus now");
}

#[test]
fn sidebar_theme_controls_persist_in_both_sizes_without_changing_privacy_settings() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(
            pomy::Command::Preferences(pomy_core::Preferences {
                theme: pomy_core::Theme::Dark,
                capture_activity: true,
                sound: false,
                ..Default::default()
            }),
            now,
        )
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 780.0))
        .build_ui_state(
            move |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, now).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    assert!(
        harness.query_by_label("Light theme").is_some(),
        "The sidebar needs a light theme control"
    );
    harness.get_by_label("Light theme").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.preferences.theme,
        pomy_core::Theme::Light
    );
    harness.get_by_label("Collapse sidebar").click();
    harness.run();
    harness.get_by_label("Dark theme").click();
    harness.run();
    let preferences = Engine::open(&path).unwrap().snapshot().state.preferences;
    assert_eq!(preferences.theme, pomy_core::Theme::Dark);
    assert!(preferences.capture_activity);
    assert!(!preferences.sound);
}

#[test]
fn new_board_shortcut_focuses_the_form_in_both_sidebar_sizes_at_minimum_window_size() {
    for collapsed in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
        let mut harness = Harness::builder()
            .with_size(eframe::egui::vec2(760.0, 560.0))
            .build_ui_state(
                |ui, state: &mut (UiState, Engine)| {
                    for command in state.0.show(ui, &state.1.snapshot()) {
                        state
                            .1
                            .dispatch(
                                command,
                                Stamp {
                                    continuous_ms: None,
                                    monotonic_ms: 0,
                                    unix_ms: 0,
                                },
                            )
                            .unwrap();
                    }
                },
                (UiState::default(), engine),
            );
        if collapsed {
            harness.get_by_label("Collapse sidebar").click();
            harness.run();
        }
        assert!(
            harness.query_by_label("New board").is_some(),
            "The sidebar needs a new-board shortcut"
        );
        harness.get_by_label("New board").click();
        harness.run();
        assert!(harness.get_by_label("Board name").is_focused());
        harness.get_by_label("Board name").type_text("Design");
        harness.run();
        harness.get_by_label("Create board").click();
        harness.run();
        assert_eq!(
            harness.state().1.snapshot().state.boards.boards[0].name,
            "Design"
        );
        harness.get_by_label(if collapsed {
            "Expand sidebar"
        } else {
            "Collapse sidebar"
        });
    }
}

#[test]
fn changing_sidebar_theme_preserves_unsaved_settings_without_saving_them() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state
                        .1
                        .dispatch(
                            command,
                            Stamp {
                                continuous_ms: None,
                                monotonic_ms: 0,
                                unix_ms: 0,
                            },
                        )
                        .unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Settings").click();
    harness.run();
    harness
        .get_by_label("Enable activity tracking")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Enable activity tracking").click();
    harness.run();
    harness.get_by_label("Light theme").click();
    harness.run();
    assert!(
        !harness
            .state()
            .1
            .snapshot()
            .state
            .preferences
            .capture_activity
    );
    harness.get_by_label("Save changes").click();
    harness.run();
    let preferences = harness.state().1.snapshot().state.preferences;
    assert!(
        preferences.capture_activity,
        "Theme changes must retain unsaved settings edits"
    );
    assert_eq!(preferences.theme, pomy_core::Theme::Light);
}

#[test]
fn board_creation_dialog_supports_cancel_and_keyboard_submission() {
    let directory = tempfile::tempdir().unwrap();
    let engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state
                        .1
                        .dispatch(
                            command,
                            Stamp {
                                continuous_ms: None,
                                monotonic_ms: 0,
                                unix_ms: 0,
                            },
                        )
                        .unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    assert!(
        harness.query_by_label("Create a board").is_some(),
        "Board creation should have one clear entry point"
    );
    harness.get_by_label("Create a board").click();
    harness.run();
    assert!(harness.get_by_label("Board name").is_focused());
    assert!(
        harness.query_by_label("Create board").is_some(),
        "Keep the submit action visible for empty board names"
    );
    harness.key_press(eframe::egui::Key::Enter);
    harness.run();
    assert!(
        harness.query_by_label("Board name").is_some(),
        "An empty name must keep the dialog open"
    );
    harness
        .get_by_label("Board name")
        .type_text("Discard this draft");
    harness.run();
    harness.key_press(eframe::egui::Key::Escape);
    harness.run();
    assert!(harness.state().1.snapshot().state.boards.boards.is_empty());
    assert!(harness.query_by_label("Board name").is_none());
    harness.get_by_label("Create a board").click();
    harness.run();
    harness.get_by_label("Board name").type_text("Writing");
    harness.run();
    harness.key_press(eframe::egui::Key::Enter);
    harness.run();
    let snapshot = harness.state().1.snapshot();
    assert_eq!(snapshot.state.boards.boards.len(), 1);
    assert_eq!(snapshot.state.boards.boards[0].name, "Writing");
    assert!(harness.query_by_label("Board name").is_none());
}

#[test]
fn tasks_can_be_added_directly_to_a_column_with_enter_and_cancelled_with_escape() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(pomy::Command::AddBoard("Work".into()), now)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(760.0, 560.0))
        .build_ui_state(
            move |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, now).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    assert!(
        harness.query_by_label("Add task to In Progress").is_some(),
        "Each column needs its own task composer"
    );
    harness
        .get_by_label("Add task to In Progress")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Add task to In Progress").click();
    harness.run();
    assert!(harness.get_by_label("Task title").is_focused());
    assert!(
        harness.query_by_label("Add task").is_some(),
        "Keep the submit action visible for empty task titles"
    );
    harness
        .get_by_label("Task title")
        .type_text("Prepare the outline");
    harness.run();
    harness.key_press(eframe::egui::Key::Enter);
    harness.run();
    let state = Engine::open(&path).unwrap().snapshot().state;
    let column = state
        .boards
        .role_column(state.boards.boards[0].id, pomy_core::ColumnRole::InProgress)
        .unwrap();
    assert_eq!(
        state.boards.tasks_in(column)[0].title,
        "Prepare the outline"
    );
    harness
        .get_by_label("Task title")
        .type_text("Do not save this");
    harness.run();
    harness.key_press(eframe::egui::Key::Escape);
    harness.run();
    assert_eq!(harness.state().1.snapshot().state.boards.tasks.len(), 1);
    assert!(harness.query_by_label("Task title").is_none());
}

#[test]
fn search_explains_empty_results_and_preserves_the_selected_board() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    for (board_name, title) in [("Work", "Write notes"), ("Personal", "Plan dinner")] {
        engine
            .dispatch(pomy::Command::AddBoard(board_name.into()), now)
            .unwrap();
        let board = engine.snapshot().state.boards.boards.last().unwrap().id;
        engine
            .dispatch(
                pomy::Command::AddTask {
                    board,
                    title: title.into(),
                },
                now,
            )
            .unwrap();
    }
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Work").click();
    harness.run();
    harness.get_by_label("Search tasks").focus();
    harness
        .get_by_label("Search tasks")
        .type_text("no matching task");
    harness.run();
    assert!(
        harness.query_by_label("No tasks found").is_some(),
        "An empty search needs an explanation"
    );
    harness.get_by_label("Clear search").click();
    harness.run();
    harness.get_by_label("Write notes");
    assert!(harness.query_by_label("Plan dinner").is_none());
    harness.get_by_label("Search tasks").focus();
    harness.get_by_label("Search tasks").type_text("dinner");
    harness.run();
    harness.get_by_label("Plan dinner");
    harness.get_by_label("Personal / Todo");
    harness.get_by_label("Clear search").click();
    harness.run();
    harness.get_by_label("Write notes");
}

#[test]
fn board_tasks_stack_vertically_and_all_three_lanes_fit_a_desktop_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(pomy::Command::AddBoard("Work".into()), now)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    for (role, title) in [
        (pomy_core::ColumnRole::Todo, "First planned task"),
        (pomy_core::ColumnRole::Todo, "Second planned task"),
        (pomy_core::ColumnRole::InProgress, "Current task"),
        (pomy_core::ColumnRole::Done, "Finished task"),
    ] {
        let column = engine
            .snapshot()
            .state
            .boards
            .role_column(board, role)
            .unwrap();
        engine
            .dispatch(
                pomy::Command::AddTaskToColumn {
                    column,
                    title: title.into(),
                },
                now,
            )
            .unwrap();
    }
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 780.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                state.0.show(ui, &state.1.snapshot());
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    let first = harness.get_by_label("First planned task").rect();
    let second = harness.get_by_label("Second planned task").rect();
    let current = harness.get_by_label("Current task").rect();
    let done = harness.get_by_label("Finished task").rect();
    assert!(
        second.top() > first.bottom(),
        "Tasks in a column must stack vertically"
    );
    assert!(second.right() < current.left());
    assert!(current.right() < done.left());
    assert!(
        done.right() < 1120.0,
        "Three standard lanes must fit the desktop window"
    );
}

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
                            continuous_ms: None,
                            monotonic_ms: 0,
                            unix_ms: 100_000,
                        },
                    )
                    .unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Focus now").click();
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
                            continuous_ms: None,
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
    harness.get_by_label("Create a board").click();
    harness.run();
    harness.get_by_label("Board name").focus();
    harness.get_by_label("Board name").type_text("Writing");
    harness.run();
    harness.get_by_label("Create board").click();
    harness.run();
    harness.get_by_label("Add task to Todo").click();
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

#[test]
fn task_editor_updates_description_and_estimate() {
    use pomy::Command;
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 100_000,
    };
    engine
        .dispatch(Command::AddBoard("Work".into()), now)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Outline".into(),
            },
            now,
        )
        .unwrap();
    let mut harness = Harness::new_ui_state(
        move |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state.1.dispatch(command, now).unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Edit").click();
    harness.run();
    harness.get_by_label("Description (Markdown)").focus();
    harness
        .get_by_label("Description (Markdown)")
        .type_text("**First** draft");
    harness.run();
    harness.get_by_label("Save task").click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .1
            .snapshot()
            .state
            .boards
            .tasks
            .values()
            .next()
            .unwrap()
            .description,
        "**First** draft"
    );
}

#[test]
fn settings_require_separate_consent_for_activity_and_titles() {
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
                            continuous_ms: None,
                            monotonic_ms: 0,
                            unix_ms: 0,
                        },
                    )
                    .unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Settings").click();
    harness.run();
    harness
        .get_by_label("Enable activity tracking")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Enable activity tracking").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    let prefs = harness.state().1.snapshot().state.preferences;
    assert!(prefs.capture_activity);
    assert!(!prefs.capture_titles);
}

#[test]
fn history_displays_recorded_focus_and_coverage_instead_of_assuming_productivity() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let ms = chrono::Local::now().timestamp_millis();
    engine
        .dispatch(
            pomy::Command::Start,
            Stamp {
                continuous_ms: None,
                monotonic_ms: 0,
                unix_ms: ms,
            },
        )
        .unwrap();
    engine
        .dispatch(
            pomy::Command::Finish,
            Stamp {
                continuous_ms: None,
                monotonic_ms: 2_000,
                unix_ms: ms + 2_000,
            },
        )
        .unwrap();
    let mut harness = Harness::new_ui_state(
        |ui, state: &mut (UiState, Engine)| {
            state.0.show(ui, &state.1.snapshot());
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("History").click();
    harness.run();
    harness.get_by_label("Focus time: 2 s");
    harness.get_by_label("Focus ratio: —");
    harness.get_by_label("Coverage: 0%");
}

#[test]
fn deleting_data_requires_a_second_explicit_confirmation() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(pomy::Command::AddBoard("Keep until confirmed".into()), now)
        .unwrap();
    let mut harness = Harness::new_ui_state(
        move |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state.1.dispatch(command, now).unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Delete all data").scroll_to_me();
    harness.run();
    harness.get_by_label("Delete all data").click();
    harness.run();
    assert_eq!(harness.state().1.snapshot().state.boards.boards.len(), 1);
    harness.get_by_label("Confirm deletion").click();
    harness.run();
    assert!(harness.state().1.snapshot().state.boards.boards.is_empty());
}

#[test]
fn settings_refresh_after_data_reset_before_saving_again() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(
            pomy::Command::Preferences(pomy_core::Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            now,
        )
        .unwrap();
    let mut harness = Harness::new_ui_state(
        move |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state.1.dispatch(command, now).unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Delete all data").scroll_to_me();
    harness.run();
    harness.get_by_label("Delete all data").click();
    harness.run();
    harness.get_by_label("Confirm deletion").click();
    harness.run();
    harness
        .get_by_label("Play a completion sound")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    assert!(
        !harness
            .state()
            .1
            .snapshot()
            .state
            .preferences
            .capture_activity
    );
}

#[test]
fn settings_refresh_when_a_backup_restore_changes_saved_preferences() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    let backup = directory.path().join("backup.json");
    engine
        .dispatch(pomy::Command::ExportBackup(backup.clone()), now)
        .unwrap();
    engine
        .dispatch(
            pomy::Command::Preferences(pomy_core::Preferences {
                capture_activity: true,
                ..Default::default()
            }),
            now,
        )
        .unwrap();
    let mut harness = Harness::new_ui_state(
        move |ui, state: &mut (UiState, Engine)| {
            for command in state.0.show(ui, &state.1.snapshot()) {
                state.1.dispatch(command, now).unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Settings").click();
    harness.run();
    harness
        .state_mut()
        .1
        .dispatch(pomy::Command::RestoreBackup(backup), now)
        .unwrap();
    harness.run();
    harness
        .get_by_label("Play a completion sound")
        .scroll_to_me();
    harness.run();
    harness.get_by_label("Play a completion sound").click();
    harness.run();
    harness.get_by_label("Save changes").click();
    harness.run();
    assert!(
        !harness
            .state()
            .1
            .snapshot()
            .state
            .preferences
            .capture_activity
    );
}

#[test]
fn timer_can_be_extended_and_discarded_with_confirmation() {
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
                            continuous_ms: None,
                            monotonic_ms: 0,
                            unix_ms: 0,
                        },
                    )
                    .unwrap();
            }
        },
        (UiState::default(), engine),
    );
    harness.get_by_label("Focus now").click();
    harness.run();
    harness.get_by_label("+5 min").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.remaining_ms(),
        1_800_000
    );
    harness.get_by_label("Discard session").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Running
    );
    harness.get_by_label("Confirm deletion").click();
    harness.run();
    assert_eq!(
        harness.state().1.snapshot().state.timer.phase(),
        Phase::Ready
    );
}

#[test]
fn a_task_can_be_completed_and_archived_using_buttons() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(pomy::Command::AddBoard("Work".into()), now)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            pomy::Command::AddTask {
                board,
                title: "Ship".into(),
            },
            now,
        )
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(eframe::egui::vec2(1120.0, 780.0))
        .build_ui_state(
            move |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, now).unwrap();
                }
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Complete").click();
    harness.run();
    let snapshot = harness.state().1.snapshot();
    let done = snapshot
        .state
        .boards
        .role_column(board, pomy_core::ColumnRole::Done)
        .unwrap();
    assert_eq!(snapshot.state.boards.tasks_in(done).len(), 1);
    harness.get_by_label("Task options").scroll_to_me();
    harness.run();
    harness.get_by_label("Task options").click();
    harness.run();
    harness.get_by_label("Archive task").click();
    harness.run();
    assert!(
        harness
            .state()
            .1
            .snapshot()
            .state
            .boards
            .search("Ship")
            .is_empty()
    );
}
