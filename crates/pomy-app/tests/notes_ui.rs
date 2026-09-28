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
        .with_size(egui::vec2(1000.0, 760.0))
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
fn quick_notes_have_a_separate_list_and_save_markdown_after_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    assert!(
        harness.query_by_label("Notes").is_some(),
        "Quick notes need their own list outside the daily journal"
    );
    harness.get_by_label("Notes").click();
    harness.run();
    harness.get_by_label("Quick note").click();
    harness.run();
    harness.event(egui::Event::Text(
        "# A quick idea\n\nKeep **this** for later.".into(),
    ));
    harness.run();
    assert_eq!(
        harness.get_by_label("Quick note text").value().as_deref(),
        Some("# A quick idea\n\nKeep **this** for later.")
    );
    harness.get_by_label("Done").click();
    harness.run();
    harness.get_by_label("A quick idea");
    assert!(harness.state().1.snapshot().state.daily_logs.is_empty());
    drop(harness);
    let mut reopened = app(&path);
    reopened.get_by_label("Notes").click();
    reopened.run();
    reopened.get_by_label("A quick idea").click();
    reopened.run();
    assert_eq!(
        reopened.get_by_label("Quick note text").value().as_deref(),
        Some("# A quick idea\n\nKeep **this** for later.")
    );
}

#[test]
fn tray_composer_reopens_the_same_draft_and_closing_does_not_discard_it() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.state().1.snapshot().state.quick_notes.is_empty());
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text("Tray thought".into()));
    harness.run();
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text(" continued".into()));
    harness.run();
    assert_eq!(
        harness.get_by_label("Quick note text").value().as_deref(),
        Some("Tray thought continued")
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    let snapshot = harness.state().1.snapshot();
    assert_eq!(snapshot.state.quick_notes.len(), 1);
    assert_eq!(
        snapshot.state.quick_notes.values().next().unwrap().markdown,
        "Tray thought continued"
    );
    harness.get_by_label("Focus now");
    harness.get_by_label("Notes").click();
    harness.run();
    harness.get_by_label("Tray thought continued").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Quick note text").value().as_deref(),
        Some("Tray thought continued")
    );
}

#[test]
fn quick_note_copy_uses_the_full_current_draft() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.state_mut().0.open_quick_note();
    harness.run();
    assert!(
        harness
            .get_by_label("Copy note")
            .accesskit_node()
            .is_disabled()
    );
    let note = "# Draft 📝\n\n**Full** markdown body\n\nLast line.";
    harness.event(egui::Event::Text(note.into()));
    harness.run();

    harness.get_by_label("Copy note").click();
    harness.step();

    assert!(
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text == note))
    );
}

#[test]
fn note_cards_copy_the_full_markdown_instead_of_the_excerpt() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    let note = "# Card title\n\n".to_owned() + &"long body 📝 ".repeat(30);
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text(note.clone()));
    harness.run();
    harness.get_by_label("Done").click();
    harness.run();
    harness.get_by_label("Notes").click();
    harness.run();

    harness.get_by_label("Copy note: Card title").click();
    harness.step();

    assert!(
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text == &note))
    );
}

#[test]
fn a_note_save_failure_keeps_the_latest_text_until_retry_and_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_note BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text("First draft".into()));
    harness.run();
    harness.get_by_label("Note not saved");
    harness.event(egui::Event::Text(" and the latest edit".into()));
    harness.run();
    harness.get_by_label("Copy note").click();
    harness.step();
    assert!(harness.output().platform_output.commands.iter().any(
        |command| matches!(command, egui::OutputCommand::CopyText(text) if text == "First draft and the latest edit")
    ));
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Notes").click();
    harness.run();
    harness
        .get_by_label("First draft and the latest edit")
        .click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Quick note text").value().as_deref(),
        Some("First draft and the latest edit")
    );
    fixture.execute_batch("DROP TRIGGER refuse_note;").unwrap();
    harness.get_by_label("Retry note save").click();
    harness.run();
    harness.get_by_label("Saved on this device");
    assert_eq!(
        Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .quick_notes
            .values()
            .next()
            .unwrap()
            .markdown,
        "First draft and the latest edit"
    );
}

#[test]
fn saved_notes_can_be_found_and_deleted_without_changing_other_notes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    for text in [
        "Shopping\n\nMilk and bread",
        "Launch idea\n\nTry a smaller release",
    ] {
        harness.state_mut().0.open_quick_note();
        harness.run();
        harness.event(egui::Event::Text(text.into()));
        harness.run();
        harness.get_by_label("Done").click();
        harness.run();
    }
    harness.get_by_label("Notes").click();
    harness.run();
    assert!(
        harness.query_by_label("Search notes").is_some(),
        "The notes list needs a way to find saved text"
    );
    harness.get_by_label("Search notes").focus();
    harness.get_by_label("Search notes").type_text("bread");
    harness.run();
    harness.get_by_label("Shopping");
    assert!(harness.query_by_label("Launch idea").is_none());
    harness.get_by_label("Delete note: Shopping").click();
    harness.run();
    harness.get_by_label("Cancel").click();
    harness.run();
    assert_eq!(harness.state().1.snapshot().state.quick_notes.len(), 2);
    harness.get_by_label("Delete note: Shopping").click();
    harness.run();
    harness.get_by_label("Confirm deletion").click();
    harness.run();
    harness.get_by_label("Clear search").click();
    harness.run();
    harness.get_by_label("Launch idea");
    assert!(harness.query_by_label("Shopping").is_none());
    let state = Engine::open(&path).unwrap().snapshot().state;
    assert_eq!(state.quick_notes.len(), 1);
    assert_eq!(
        state.quick_notes.values().next().unwrap().markdown,
        "Launch idea\n\nTry a smaller release"
    );
}

#[test]
fn background_flush_saves_the_latest_note_even_with_delayed_acknowledgements() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, Vec<pomy::Command>)| {
                state.2.extend(state.0.show(ui, &state.1.snapshot()));
            },
            (UiState::default(), Engine::open(&path).unwrap(), Vec::new()),
        );
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text("  ".into()));
    harness.step();
    harness.event(egui::Event::Text("First".into()));
    harness.step();
    harness.event(egui::Event::Text(" and latest".into()));
    harness.step();
    assert_eq!(
        harness.get_by_label("Quick note text").value().as_deref(),
        Some("  First and latest"),
        "Typing must preserve leading whitespace between frames"
    );
    // Hiding the native window stops rendering. The host must drain the latest
    // edit after the earlier command completes, without requiring a GUI frame.
    let (view, engine, queue) = harness.state_mut();
    for command in queue.drain(..) {
        engine.dispatch(command, NOW).unwrap();
    }
    let mut sent = 0;
    loop {
        let commands = view.save_pending_logs(&engine.snapshot());
        if commands.is_empty() {
            break;
        }
        for command in commands {
            engine.dispatch(command, NOW).unwrap();
            sent += 1;
        }
        assert!(sent < 4, "Acknowledged notes must stop requesting saves");
    }
    let state = Engine::open(&path).unwrap().snapshot().state;
    assert_eq!(state.quick_notes.len(), 1);
    assert_eq!(
        state.quick_notes.values().next().unwrap().markdown,
        "  First and latest"
    );
}

#[test]
fn notes_and_the_composer_fit_the_minimum_window_in_both_themes() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness.set_size(egui::vec2(760.0, 560.0));
    harness.run();
    for theme in ["Light theme", "Dark theme"] {
        harness.get_by_label(theme).click();
        harness.run();
        harness.get_by_label("Notes").click();
        harness.run();
        for label in ["Search notes", "Quick note", "Light theme", "Dark theme"] {
            let rect = harness.get_by_label(label).rect();
            assert!(
                rect.min.x >= 0.0
                    && rect.max.x <= 760.0
                    && rect.min.y >= 0.0
                    && rect.max.y <= 560.0,
                "{label} must remain reachable: {rect:?}"
            );
        }
        harness.get_by_label("Quick note").click();
        harness.run();
        let title = format!("{theme} long note");
        harness.event(egui::Event::Text(format!(
            "{title}\n{}",
            "long note\n".repeat(60)
        )));
        harness.run();
        for label in ["Close quick note", "Done", "Copy note"] {
            let rect = harness.get_by_label(label).rect();
            assert!(
                rect.min.x >= 0.0
                    && rect.max.x <= 760.0
                    && rect.min.y >= 0.0
                    && rect.max.y <= 560.0,
                "{label} must remain reachable with a long note: {rect:?}"
            );
        }
        harness.get_by_label("Done").click();
        harness.run();
        let copy_rect = harness.get_by_label(&format!("Copy note: {title}")).rect();
        assert!(
            copy_rect.min.x >= 0.0
                && copy_rect.max.x <= 760.0
                && copy_rect.min.y >= 0.0
                && copy_rect.max.y <= 560.0,
            "Copy note must remain reachable in the list: {copy_rect:?}"
        );
    }
}

#[test]
fn reopening_a_native_window_refocuses_the_existing_note() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = app(&path);
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text("Before hiding".into()));
    harness.run();
    harness.state_mut().0.open_quick_note();
    // The closing Wayland window may render once after a Show request. Keep
    // the UI state but recreate its egui context just as the desktop host does.
    harness.run();
    let view = std::mem::take(&mut harness.state_mut().0);
    drop(harness);
    let mut reopened = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    state.1.dispatch(command, NOW).unwrap();
                }
            },
            (view, Engine::open(&path).unwrap()),
        );
    reopened.run();
    reopened.event(egui::Event::Text(" and after reopening".into()));
    reopened.run();
    assert_eq!(
        reopened.get_by_label("Quick note text").value().as_deref(),
        Some("Before hiding and after reopening")
    );
}

#[test]
fn a_quick_note_does_not_submit_or_discard_an_underlying_task_draft() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = app(&directory.path().join("pomy.db"));
    harness
        .state_mut()
        .1
        .dispatch(pomy::Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = harness.state().1.snapshot().state.boards.boards[0].id;
    harness
        .state_mut()
        .1
        .dispatch(
            pomy::Command::AddTask {
                board,
                title: "Original task".into(),
            },
            NOW,
        )
        .unwrap();
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Edit").click();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("Unsubmitted task draft".into()));
    harness.run();
    harness.state_mut().0.open_quick_note();
    harness.run();
    harness.event(egui::Event::Text("A passing thought".into()));
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Enter);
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
            .title,
        "Original task",
        "Quick-note keystrokes must not submit a covered task editor"
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        harness.get_by_label("Title").value().as_deref(),
        Some("Unsubmitted task draft")
    );
}
