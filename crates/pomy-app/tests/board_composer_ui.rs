use eframe::egui;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use pomy::{Engine, UiState};
use pomy_core::Stamp;

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 1_790_000_000_000,
};

fn app(path: &std::path::Path) -> Harness<'static, (UiState, Engine)> {
    Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    let _ = state.1.dispatch(command, NOW);
                }
            },
            (UiState::default(), Engine::open(path).unwrap()),
        )
}

#[test]
fn board_draft_survives_outside_clicks_and_explicit_close_discards_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.get_by_label("New board").click();
    harness.run();
    harness
        .get_by_label("Board name")
        .type_text("Keep this draft");
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerMoved(egui::pos2(745.0, 545.0)));
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(745.0, 545.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert!(
        harness.query_by_label("Board name").is_some(),
        "An outside click must not discard the board draft"
    );
    assert_eq!(
        harness.get_by_label("Board name").value().as_deref(),
        Some("Keep this draft")
    );
    harness.get_by_label("Close board dialog").click();
    harness.run();
    assert!(harness.state().1.snapshot().state.boards.boards.is_empty());
    harness.get_by_label("New board").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Board name").value().as_deref(),
        Some("")
    );
}

#[test]
fn empty_submission_explains_the_problem_and_controls_fit_both_themes() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    for theme in ["Light theme", "Dark theme"] {
        harness.get_by_label(theme).click();
        harness.run();
        harness.get_by_label("New board").click();
        harness.run();
        harness.event(egui::Event::Text("   ".into()));
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert!(
            harness.query_by_label("Give your board a name.").is_some(),
            "Explain why an empty name cannot be submitted"
        );
        assert!(
            harness
                .get_by_label("Create board")
                .accesskit_node()
                .is_disabled()
        );
        assert!(harness.get_by_label("Board name").is_focused());
        for label in [
            "Board name",
            "Create board",
            "Cancel",
            "Close board dialog",
            "Starts with three columns",
        ] {
            let rect = harness.get_by_label(label).rect();
            assert!(
                rect.min.x >= 0.0
                    && rect.max.x <= 760.0
                    && rect.min.y >= 0.0
                    && rect.max.y <= 560.0,
                "{label} must fit the minimum window: {rect:?}"
            );
        }
        assert!(harness.get_by_label("Board name").rect().height() >= 40.0);
        assert!(
            harness.get_by_label("Create board").rect().min.x
                > harness.get_by_label("Cancel").rect().max.x
        );
        harness.key_press(egui::Key::Escape);
        harness.run();
    }
}

#[test]
fn failed_creation_keeps_the_name_until_retry_saves_exactly_one_board() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_board BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
    harness.get_by_label("New board").click();
    harness.run();
    harness.get_by_label("Board name").type_text("  Studio  ");
    harness.run();
    harness.get_by_label("Create board").click();
    harness.run();
    assert!(
        harness.query_by_label("Board name").is_some(),
        "A failed create must retain the dialog and its draft"
    );
    assert_eq!(
        harness.get_by_label("Board name").value().as_deref(),
        Some("  Studio  ")
    );
    harness.get_by_label("Board not saved");
    fixture.execute_batch("DROP TRIGGER refuse_board;").unwrap();
    harness.get_by_label("Retry board save").click();
    harness.run();
    assert!(harness.query_by_label("Board name").is_none());
    let boards = Engine::open(&path).unwrap().snapshot().state.boards.boards;
    assert_eq!(boards.len(), 1);
    assert_eq!(boards[0].name, "Studio");
    assert_eq!(
        boards[0]
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["Todo", "In Progress", "Done"]
    );
}

#[test]
fn queued_creation_ignores_same_named_boards_and_recovers_after_an_unrelated_save_failure() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(pomy::Command::AddBoard("Studio".into()), NOW)
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, Vec<pomy::Command>)| {
                state.2.extend(state.0.show(ui, &state.1.snapshot()));
            },
            (UiState::default(), engine, Vec::new()),
        );
    harness.get_by_label("New board").click();
    harness.run();
    harness.get_by_label("Board name").type_text("Studio");
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.get_by_label("Creating…");
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().2.len(),
        1,
        "Repeated Enter must not queue duplicate boards"
    );
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_board BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
    assert!(
        harness
            .state_mut()
            .1
            .dispatch(pomy::Command::AddBoard("Other".into()), NOW)
            .is_err()
    );
    for command in std::mem::take(&mut harness.state_mut().2) {
        assert!(harness.state_mut().1.dispatch(command, NOW).is_err());
    }
    harness.run();
    // Let the dialog settle after the externally delivered error snapshot.
    harness.run();
    harness.get_by_label("Close board dialog").click();
    harness.run();
    assert!(
        harness.query_by_label("Board name").is_none(),
        "Close dismisses the failed board dialog"
    );
    fixture.execute_batch("DROP TRIGGER refuse_board;").unwrap();
    harness.get_by_label("Retry saving").click();
    harness.run();
    assert_eq!(
        harness.state().2.len(),
        1,
        "Retry saving must queue a command"
    );
    for _ in 0..4 {
        for command in std::mem::take(&mut harness.state_mut().2) {
            harness.state_mut().1.dispatch(command, NOW).unwrap();
        }
        harness.run();
    }
    assert_eq!(
        Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .boards
            .boards
            .iter()
            .filter(|b| b.name == "Studio")
            .count(),
        2,
        "Retry must recover the rejected creation without confusing it with the existing board"
    );
}
