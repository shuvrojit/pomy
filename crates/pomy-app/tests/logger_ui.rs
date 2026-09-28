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
    unix_ms: 100_000,
};

fn logger(path: &std::path::Path) -> Harness<'static, (UiState, Engine)> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    let _ = state.1.dispatch(command, NOW);
                }
            },
            (UiState::default(), Engine::open(path).unwrap()),
        );
    assert!(
        harness.query_by_label("Logger").is_some(),
        "The sidebar needs a daily Logger page"
    );
    harness.get_by_label("Logger").click();
    harness.run();
    harness
}

fn choose_date(harness: &mut Harness<'_, (UiState, Engine)>, date: &str) {
    harness.get_by_label("Log date").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text(date.into()));
    harness.run();
    harness.get_by_label("Open date").click();
    harness.run();
}

#[test]
fn copy_log_sends_the_selected_days_full_markdown_to_the_clipboard_in_write_and_preview() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let markdown = "# আজকের কাজ\n\n  Keep **formatting** and [@Task](pomy://task/00000000-0000-0000-0000-000000000001).\n";
    engine
        .dispatch(
            pomy::Command::SaveDailyLog {
                date: "2026-09-01".into(),
                markdown: markdown.into(),
                edit_id: None,
            },
            NOW,
        )
        .unwrap();
    engine
        .dispatch(
            pomy::Command::SaveDailyLog {
                date: "2026-09-02".into(),
                markdown: "A different day".into(),
                edit_id: None,
            },
            NOW,
        )
        .unwrap();
    let copied = std::rc::Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let output = copied.clone();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 560.0))
        .build_ui_state(
            move |ui, state: &mut (UiState, Engine)| {
                for command in state.0.show(ui, &state.1.snapshot()) {
                    let _ = state.1.dispatch(command, NOW);
                }
                ui.output(|out| {
                    for command in &out.commands {
                        if let egui::OutputCommand::CopyText(text) = command {
                            output.borrow_mut().push(text.clone());
                        }
                    }
                });
            },
            (UiState::default(), engine),
        );
    harness.get_by_label("Logger").click();
    harness.run();
    choose_date(&mut harness, "2026-09-03");
    assert!(
        harness
            .get_by_label("Copy log")
            .accesskit_node()
            .is_disabled()
    );
    choose_date(&mut harness, "2026-09-01");
    for (theme, mode) in [("Light theme", "Write"), ("Dark theme", "Preview")] {
        harness.get_by_label(theme).click();
        harness.run();
        harness.get_by_label(mode).click();
        harness.run();
        let rect = harness.get_by_label("Copy log").rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 760.0 && rect.min.y >= 0.0 && rect.max.y <= 560.0,
            "Copy must fit the minimum window: {rect:?}"
        );
        harness.get_by_label("Copy log").click();
        harness.run();
        assert_eq!(
            copied.borrow_mut().drain(..).collect::<Vec<_>>(),
            [markdown]
        );
    }
    harness.get_by_label("Next day").click();
    harness.run();
    harness.get_by_label("Copy log").click();
    harness.run();
    assert_eq!(*copied.borrow(), ["A different day"]);
    assert_eq!(
        harness.state().1.snapshot().state.daily_logs["2026-09-01"],
        markdown
    );
    let fixture = rusqlite::Connection::open(directory.path().join("pomy.db")).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_log BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;").unwrap();
    harness.get_by_label("Write").click();
    harness.run();
    harness.get_by_label("Daily log").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("First unsaved version".into()));
    harness.run();
    assert!(harness.state().1.snapshot().error.is_some());
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("Latest **unsaved** draft\n".into()));
    harness.run();
    copied.borrow_mut().clear();
    harness.get_by_label("Copy log").click();
    harness.run();
    assert_eq!(*copied.borrow(), ["Latest **unsaved** draft\n"]);
}

#[test]
fn daily_markdown_saves_automatically_and_dates_keep_separate_entries_after_reopening() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = logger(&path);
    assert_eq!(
        harness.get_by_label("Log date").value().unwrap(),
        chrono::Local::now().format("%Y-%m-%d").to_string()
    );
    harness.get_by_label("Daily log").focus();
    harness
        .get_by_label("Daily log")
        .type_text("**A good day**");
    harness.run();
    harness.get_by_label("Saved on this device");
    choose_date(&mut harness, "2026-09-01");
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("")
    );
    harness.get_by_label("Daily log").focus();
    harness.get_by_label("Daily log").type_text("Earlier note");
    harness.run();
    harness.get_by_label("Today").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("**A good day**")
    );
    drop(harness);
    let mut reopened = logger(&path);
    assert_eq!(
        reopened.get_by_label("Daily log").value().as_deref(),
        Some("**A good day**")
    );
    choose_date(&mut reopened, "2026-09-01");
    assert_eq!(
        reopened.get_by_label("Daily log").value().as_deref(),
        Some("Earlier note")
    );
}

#[test]
fn task_mentions_are_searchable_at_the_cursor_and_open_the_linked_task_from_preview() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(pomy::Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    for title in ["Write [project] brief", "Review release"] {
        engine
            .dispatch(
                pomy::Command::AddTask {
                    board,
                    title: title.into(),
                },
                NOW,
            )
            .unwrap();
    }
    let task = engine
        .snapshot()
        .state
        .boards
        .tasks
        .values()
        .find(|t| t.title.starts_with("Write"))
        .unwrap()
        .id;
    drop(engine);
    let mut harness = logger(&path);
    harness.get_by_label("Daily log").focus();
    harness.get_by_label("Daily log").type_text("আজ @Write");
    harness.run();
    assert!(
        harness.query_by_label("Mention task search").is_some(),
        "Typing @ should open task suggestions"
    );
    assert!(harness.query_by_label("Review release · Work").is_none());
    harness.get_by_label("Write [project] brief · Work").click();
    harness.run();
    let expected = format!("আজ [@Write \\[project\\] brief](pomy://task/{task}) ");
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some(expected.as_str())
    );
    harness.get_by_label("Daily log").type_text("went well.");
    harness.run();
    harness.get_by_label("Preview").click();
    harness.run();
    harness.get_by_label("@Write [project] brief").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Title").value().as_deref(),
        Some("Write [project] brief")
    );
    harness.get_by_label("Cancel").click();
    harness.run();
    harness.get_by_label("Write").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Daily log").value().unwrap(),
        format!("{expected}went well.")
    );
}

#[test]
fn the_calendar_selects_leap_days_and_invalid_dates_preserve_the_open_entry_in_a_small_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = logger(&directory.path().join("pomy.db"));
    harness.set_size(egui::vec2(760.0, 560.0));
    harness.run();
    choose_date(&mut harness, "2032-02-18");
    harness.get_by_label("Daily log").focus();
    harness.get_by_label("Daily log").type_text("Keep this day");
    harness.run();
    choose_date(&mut harness, "2032-02-30");
    harness.get_by_label("Enter a valid date as YYYY-MM-DD.");
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("Keep this day")
    );
    assert!(
        harness.query_by_label("Calendar").is_some(),
        "Dates should also be selectable from a calendar"
    );
    harness.get_by_label("Calendar").click();
    harness.run();
    harness.get_by_label("2032-02-29").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Log date").value().as_deref(),
        Some("2032-02-29")
    );
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("")
    );
    for label in [
        "Daily log",
        "Mention task",
        "Saved on this device",
        "Collapse sidebar",
        "Light theme",
    ] {
        let rect = harness.get_by_label(label).rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 760.0 && rect.min.y >= 0.0 && rect.max.y <= 560.0,
            "{label} must fit the small window: {rect:?}"
        );
    }
    choose_date(&mut harness, "2032-02-18");
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("Keep this day")
    );
}

#[test]
fn calendar_browsing_stays_open_and_adjacent_days_open_their_saved_entry() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = logger(&directory.path().join("pomy.db"));
    choose_date(&mut harness, "2026-08-31");
    harness.get_by_label("Daily log").focus();
    harness.get_by_label("Daily log").type_text("August notes");
    harness.run();
    choose_date(&mut harness, "2026-09-27");
    harness.get_by_label("Calendar").click();
    harness.run();
    harness.get_by_label("Previous month").click();
    harness.run();
    assert!(
        harness.query_by_label("Next month").is_some(),
        "Browsing months must keep the calendar open"
    );
    assert_eq!(
        harness.get_by_label("Log date").value().as_deref(),
        Some("2026-09-27")
    );
    harness.get_by_label("Next month").click();
    harness.run();
    assert!(
        harness.query_by_label("2026-08-31").is_some(),
        "Adjacent month days should fill the first and last week"
    );
    harness.get_by_label("2026-08-31").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Log date").value().as_deref(),
        Some("2026-08-31")
    );
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("August notes")
    );
    assert!(
        harness.query_by_label("Previous month").is_none(),
        "Selecting a date closes the picker"
    );
}

#[test]
fn calendar_today_action_and_keyboard_dismissal_preserve_the_selected_day() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = logger(&directory.path().join("pomy.db"));
    choose_date(&mut harness, "2026-08-31");
    harness.get_by_label("Daily log").focus();
    harness
        .get_by_label("Daily log")
        .type_text("Keep August notes");
    harness.run();
    harness.get_by_label("Calendar").click();
    harness.run();
    assert!(
        harness.query_by_label("Go to today").is_some(),
        "The popup needs a quick route back to today"
    );
    assert!(
        harness
            .get_by_label("2026-08-31")
            .accesskit_node()
            .description()
            .unwrap_or_default()
            .contains("Has a log")
    );
    harness.get_by_label("Next month").focus();
    harness.run();
    harness.key_press(egui::Key::Enter);
    harness.run();
    harness.get_by_label("September 2026");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Previous month").is_none());
    assert_eq!(
        harness.get_by_label("Log date").value().as_deref(),
        Some("2026-08-31")
    );
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("Keep August notes")
    );
    harness.get_by_label("Calendar").click();
    harness.run();
    harness.get_by_label("August 2026");
    harness.get_by_label("Go to today").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Log date").value().unwrap(),
        chrono::Local::now().date_naive().to_string()
    );
    assert!(harness.query_by_label("Previous month").is_none());
}

#[test]
fn six_week_calendar_keeps_date_and_navigation_controls_reachable_in_a_small_window() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = logger(&directory.path().join("pomy.db"));
    harness.set_size(egui::vec2(760.0, 560.0));
    harness.run();
    choose_date(&mut harness, "2026-08-31");
    for theme in ["Light theme", "Dark theme"] {
        harness.get_by_label(theme).click();
        harness.run();
        harness.get_by_label("Calendar").click();
        harness.run();
        for label in [
            "Previous month",
            "Next month",
            "2026-07-27",
            "2026-08-01",
            "2026-08-31",
            "2026-09-06",
            "Go to today",
        ] {
            let rect = harness.get_by_label(label).rect();
            assert!(
                rect.min.x >= 0.0
                    && rect.max.x <= 760.0
                    && rect.min.y >= 0.0
                    && rect.max.y <= 560.0,
                "{theme}: {label} must fit the small window: {rect:?}"
            );
        }
        for day in ["2026-08-01", "2026-08-31"] {
            let rect = harness.get_by_label(day).rect();
            assert!(
                rect.width() >= 36.0 && rect.height() >= 36.0,
                "Day buttons need a comfortable pointer target: {rect:?}"
            );
        }
        harness.get_by_label("2026-08-31").focus();
        harness.run();
        harness.key_press(egui::Key::Enter);
        harness.run();
        assert!(harness.query_by_label("Previous month").is_none());
        assert_eq!(
            harness.get_by_label("Log date").value().as_deref(),
            Some("2026-08-31")
        );
    }
}

#[test]
fn a_failed_save_keeps_the_latest_draft_across_pages_and_dates_until_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = logger(&path);
    let today = chrono::Local::now().date_naive().to_string();
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_log BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture write failure'); END;").unwrap();
    harness.get_by_label("Daily log").focus();
    harness
        .get_by_label("Daily log")
        .type_text("Do not lose this");
    harness.run();
    assert!(harness.state().1.snapshot().error.is_some());
    harness.get_by_label("Log not saved — use Retry saving above.");
    harness.get_by_label("Boards").click();
    harness.run();
    harness.get_by_label("Logger").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("Do not lose this")
    );
    harness.get_by_label("Daily log").focus();
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("The latest draft".into()));
    harness.run();
    choose_date(&mut harness, "2026-08-01");
    fixture.execute_batch("DROP TRIGGER refuse_log;").unwrap();
    harness.get_by_label("Retry saving").click();
    harness.run();
    harness.get_by_label("Today").click();
    harness.run();
    harness.get_by_label("Saved on this device");
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("The latest draft")
    );
    assert_eq!(
        Engine::open(&path).unwrap().snapshot().state.daily_logs[&today],
        "The latest draft"
    );
}

#[test]
fn manual_mentions_replace_the_selection_and_remain_linked_after_a_task_is_renamed_or_archived() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(pomy::Command::AddBoard("Work".into()), NOW)
        .unwrap();
    let board = engine.snapshot().state.boards.boards[0].id;
    engine
        .dispatch(
            pomy::Command::AddTask {
                board,
                title: "Shipped feature".into(),
            },
            NOW,
        )
        .unwrap();
    let id = *engine.snapshot().state.boards.tasks.keys().next().unwrap();
    engine
        .dispatch(pomy::Command::ArchiveTask { id, archived: true }, NOW)
        .unwrap();
    drop(engine);
    let mut harness = logger(&path);
    harness.get_by_label("Daily log").focus();
    harness
        .get_by_label("Daily log")
        .type_text("team@example.com");
    harness.run();
    assert!(
        harness.query_by_label("Mention task search").is_none(),
        "Email addresses must not trigger task suggestions"
    );
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.run();
    harness.get_by_label("Mention task").click();
    harness.run();
    harness
        .get_by_label("Shipped feature · Work (archived)")
        .click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Daily log").value().unwrap(),
        format!("[@Shipped feature](pomy://task/{id}) ")
    );
    harness
        .state_mut()
        .1
        .dispatch(
            pomy::Command::EditTask {
                id,
                title: "Renamed feature".into(),
                description: String::new(),
                estimate: 25,
            },
            NOW,
        )
        .unwrap();
    harness.get_by_label("Preview").click();
    harness.run();
    harness.get_by_label("@Renamed feature").click();
    harness.run();
    assert_eq!(
        harness.get_by_label("Title").value().as_deref(),
        Some("Renamed feature")
    );
}

#[test]
fn cancelling_a_mention_allows_literal_at_text_without_reopening_the_picker() {
    let directory = tempfile::tempdir().unwrap();
    let mut harness = logger(&directory.path().join("pomy.db"));
    harness.get_by_label("Daily log").focus();
    harness.get_by_label("Daily log").type_text("@tomorrow");
    harness.run();
    harness.get_by_label("Cancel mention").click();
    harness.run();
    harness.get_by_label("Daily log").type_text(" is just text");
    harness.run();
    assert!(
        harness.query_by_label("Mention task search").is_none(),
        "Cancel should allow continuing with literal @ text"
    );
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("@tomorrow is just text")
    );
    harness.get_by_label("Daily log").type_text(" @new");
    harness.run();
    harness.get_by_label("Mention task search");
    harness.key_press(egui::Key::Escape);
    harness.run();
    harness.get_by_label("Next day").click();
    harness.run();
    harness.get_by_label("Daily log").focus();
    harness.get_by_label("Daily log").type_text("@new");
    harness.run();
    harness.get_by_label("Mention task search");
}

#[test]
fn undoing_while_a_save_is_queued_never_replaces_the_latest_text_with_an_older_snapshot() {
    use std::collections::VecDeque;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let today = chrono::Local::now().date_naive().to_string();
    engine
        .dispatch(
            pomy::Command::SaveDailyLog {
                date: today.clone(),
                markdown: "Original".into(),
                edit_id: None,
            },
            NOW,
        )
        .unwrap();
    // Model the desktop's asynchronous command delivery using the public UI and
    // real engine. Process each queued command only when this test releases it.
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, VecDeque<pomy::Command>)| {
                state.2.extend(state.0.show(ui, &state.1.snapshot()));
            },
            (UiState::default(), engine, VecDeque::new()),
        );
    harness.get_by_label("Logger").click();
    harness.run();
    harness.get_by_label("Daily log").focus();
    harness.step();
    for text in ["Changed", "Original"] {
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        harness.event(egui::Event::Text(text.into()));
        harness.step();
    }
    let first = harness.state_mut().2.pop_front().unwrap();
    harness.state_mut().1.dispatch(first, NOW).unwrap();
    harness.step();
    assert_eq!(
        harness.get_by_label("Daily log").value().as_deref(),
        Some("Original"),
        "The older save must not replace the latest draft"
    );
    while let Some(command) = harness.state_mut().2.pop_front() {
        harness.state_mut().1.dispatch(command, NOW).unwrap();
        harness.step();
    }
    harness.run();
    harness.get_by_label("Saved on this device");
    assert_eq!(
        Engine::open(&path).unwrap().snapshot().state.daily_logs[&today],
        "Original"
    );
}

#[test]
fn background_saving_flushes_the_latest_draft_without_rendering_another_frame() {
    use std::collections::VecDeque;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 760.0))
        .build_ui_state(
            |ui, state: &mut (UiState, Engine, VecDeque<pomy::Command>)| {
                state.2.extend(state.0.show(ui, &state.1.snapshot()));
            },
            (
                UiState::default(),
                Engine::open(&path).unwrap(),
                VecDeque::new(),
            ),
        );
    harness.get_by_label("Logger").click();
    harness.run();
    harness.get_by_label("Daily log").focus();
    harness.step();
    harness.event(egui::Event::Text("First".into()));
    harness.step();
    harness.event(egui::Event::Text(" and latest".into()));
    harness.step();
    // Closing the native window stops drawing. Complete the old request, then
    // let the desktop host save the remaining draft without another GUI frame.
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
        assert!(sent < 4, "Acknowledged drafts must stop requesting saves");
    }
    assert_eq!(sent, 1);
    let today = chrono::Local::now().date_naive().to_string();
    assert_eq!(
        Engine::open(&path).unwrap().snapshot().state.daily_logs[&today],
        "First and latest"
    );
}

#[test]
fn a_log_rejected_after_an_unrelated_storage_failure_is_resubmitted_after_retry() {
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
    harness.get_by_label("Logger").click();
    harness.run();
    harness.get_by_label("Daily log").focus();
    harness.step();
    harness.event(egui::Event::Text("Keep this queued entry".into()));
    harness.step();
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_log BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture write failure'); END;").unwrap();
    let (view, engine, queue) = harness.state_mut();
    assert!(
        engine
            .dispatch(pomy::Command::AddBoard("Work".into()), NOW)
            .is_err()
    );
    for command in queue.drain(..) {
        assert!(engine.dispatch(command, NOW).is_err());
    }
    assert!(view.save_pending_logs(&engine.snapshot()).is_empty());
    fixture.execute_batch("DROP TRIGGER refuse_log;").unwrap();
    engine.dispatch(pomy::Command::RetrySave, NOW).unwrap();
    let commands = view.save_pending_logs(&engine.snapshot());
    assert_eq!(
        commands.len(),
        1,
        "Retry must resubmit a log rejected before it reached storage"
    );
    for command in commands {
        engine.dispatch(command, NOW).unwrap();
    }
    assert!(view.save_pending_logs(&engine.snapshot()).is_empty());
    let today = chrono::Local::now().date_naive().to_string();
    assert_eq!(
        Engine::open(&path).unwrap().snapshot().state.daily_logs[&today],
        "Keep this queued entry"
    );
}
