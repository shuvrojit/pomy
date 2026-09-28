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
    unix_ms: 100_000,
};

fn editor(path: &std::path::Path) -> Harness<'static, (UiState, Engine)> {
    let mut engine = Engine::open(path).unwrap();
    engine
        .dispatch(Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            Command::AddTask {
                board,
                title: "Outline".into(),
            },
            NOW,
        )
        .unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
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
    harness.get_by_label("Edit").click();
    harness.run();
    harness
}

#[test]
fn a_blank_title_cannot_be_saved_and_the_editor_stays_usable_in_a_small_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = editor(&directory.path().join("pomy.db"));
    harness.get_by_label("Title").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("   ".into()));
    harness.run();
    assert_eq!(
        harness.get_by_label("Title").value().as_deref(),
        Some("   ")
    );
    assert!(
        harness
            .get_by_label("Save task")
            .accesskit_node()
            .is_disabled()
    );
    harness.get_by_label("Give this task a title.");
    let title = harness.get_by_label("Title").rect();
    let description = harness.get_by_label("Description (Markdown)").rect();
    assert!(
        (title.width() - description.width()).abs() < 2.0,
        "Fields should use the full editor width"
    );
    for label in ["Save task", "Cancel", "Estimate in minutes"] {
        let rect = harness.get_by_label(label).rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 760.0 && rect.min.y >= 0.0 && rect.max.y <= 560.0,
            "{label} must fit the window"
        );
    }
    harness.get_by_label("Cancel").click();
    harness.run();
    assert!(harness.query_by_label("Save task").is_none());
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
            .title,
        "Outline"
    );
}

#[test]
fn preview_keeps_the_draft_and_keyboard_save_persists_every_field() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = editor(&path);
    // Opening the editor puts the title in keyboard focus.
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("  Revised outline  ".into()));
    harness.run();
    harness.get_by_label("Description (Markdown)").focus();
    harness
        .get_by_label("Description (Markdown)")
        .type_text("**First** draft");
    harness.run();
    harness.get_by_label("Preview").click();
    harness.run();
    harness.get_by_label("First draft\n");
    harness.get_by_label("Write").click();
    harness.run();
    assert_eq!(
        harness
            .get_by_label("Description (Markdown)")
            .value()
            .as_deref(),
        Some("**First** draft")
    );
    harness.get_by_label("Estimate in minutes").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("45".into()));
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
    harness.run();
    assert!(harness.query_by_label("Save task").is_none());
    let saved = Engine::open(&path).unwrap().snapshot();
    let task = saved.state.boards.tasks.values().next().unwrap();
    assert_eq!(task.title, "Revised outline");
    assert_eq!(task.description, "**First** draft");
    assert_eq!(task.estimate_minutes, 45);
}

#[test]
fn outside_clicks_keep_the_draft_and_escape_discards_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = editor(&directory.path().join("pomy.db"));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("Unsaved draft".into()));
    harness.run();
    harness.event(egui::Event::PointerMoved(egui::pos2(15.0, 15.0)));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(15.0, 15.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run();
    }
    assert_eq!(
        harness.get_by_label("Title").value().as_deref(),
        Some("Unsaved draft")
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(
        harness.query_by_label("Save task").is_none(),
        "Escape cancels editing"
    );
    harness.get_by_label("Edit").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Title").value().as_deref(),
        Some("Outline")
    );
    harness.get_by_label("Close task editor").click();
    harness.run();
    assert!(harness.query_by_label("Save task").is_none());
}

#[test]
fn a_failed_write_keeps_the_editor_open_until_retry_saves_the_draft() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = editor(&path);
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_edit BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture storage failure'); END;").unwrap();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("Revised outline".into()));
    harness.run();
    harness.get_by_label("Save task").click();
    harness.run();
    assert!(harness.state().1.snapshot().error.is_some());
    assert!(
        harness.query_by_label("Title").is_some(),
        "The editor must retain its draft after a failed save"
    );
    harness.get_by_label("Changes not saved");
    assert!(
        harness.get_by_label("Title").accesskit_node().is_disabled(),
        "Edits must not change while waiting for the pending save"
    );
    let retry = harness.get_by_label("Retry save");
    assert!(retry.rect().max.y <= 560.0);
    fixture.execute_batch("DROP TRIGGER refuse_edit;").unwrap();
    // Use the public engine API to check durable state after removing the fixture fault.
    assert_eq!(
        Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .boards
            .tasks
            .values()
            .next()
            .unwrap()
            .title,
        "Outline"
    );
    harness.get_by_label("Retry save").click();
    harness.run();
    assert!(harness.state().1.snapshot().error.is_none());
    assert!(harness.query_by_label("Title").is_none());
    assert_eq!(
        Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .boards
            .tasks
            .values()
            .next()
            .unwrap()
            .title,
        "Revised outline"
    );
}
