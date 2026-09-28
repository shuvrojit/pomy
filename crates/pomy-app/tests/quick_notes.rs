use pomy::{Command, Engine};
use pomy_core::Stamp;
use std::collections::BTreeMap;
use uuid::Uuid;

fn at(unix_ms: i64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms,
    }
}

#[test]
fn quick_notes_are_separate_timestamped_records_and_persist_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let id = Uuid::new_v4();
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "Daily".into(),
            },
            at(10),
        )
        .unwrap();
    engine
        .dispatch(
            Command::SaveQuickNote {
                id,
                markdown: "**quick**".into(),
                edit_id: None,
            },
            at(20),
        )
        .unwrap();
    let first = engine.snapshot();
    let note = &first.state.quick_notes[&id];
    assert_eq!(note.markdown, "**quick**");
    assert_eq!((note.created_at_ms, note.updated_at_ms), (20, 20));
    assert_eq!(
        first.state.daily_logs,
        BTreeMap::from([("2026-09-27".into(), "Daily".into())])
    );

    engine
        .dispatch(
            Command::SaveQuickNote {
                id,
                markdown: "Edited".into(),
                edit_id: None,
            },
            at(30),
        )
        .unwrap();
    let edited = engine.snapshot();
    let note = &edited.state.quick_notes[&id];
    assert_eq!(note.markdown, "Edited");
    assert_eq!((note.created_at_ms, note.updated_at_ms), (20, 30));
    engine
        .dispatch(
            Command::SaveQuickNote {
                id,
                markdown: String::new(),
                edit_id: None,
            },
            at(25),
        )
        .unwrap();
    let cleared = engine.snapshot();
    let note = &cleared.state.quick_notes[&id];
    assert_eq!(note.markdown, "");
    assert_eq!((note.created_at_ms, note.updated_at_ms), (20, 30));
    drop(engine);
    let reopened = Engine::open(&path).unwrap().snapshot();
    assert_eq!(reopened.state.quick_notes, cleared.state.quick_notes);
    assert_eq!(reopened.state.daily_logs, cleared.state.daily_logs);
}

#[test]
fn quick_note_delete_and_history_reset_have_separate_scope() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let id = Uuid::new_v4();
    engine
        .dispatch(
            Command::SaveDailyLog {
                date: "2026-09-27".into(),
                edit_id: None,
                markdown: "Daily".into(),
            },
            at(10),
        )
        .unwrap();
    engine
        .dispatch(
            Command::SaveQuickNote {
                id,
                markdown: "Quick".into(),
                edit_id: None,
            },
            at(20),
        )
        .unwrap();
    engine.dispatch(Command::Start, at(30)).unwrap();
    engine.dispatch(Command::Finish, at(40)).unwrap();
    engine.dispatch(Command::DeleteHistory, at(40)).unwrap();
    assert_eq!(engine.snapshot().state.quick_notes[&id].markdown, "Quick");
    assert_eq!(engine.snapshot().state.daily_logs["2026-09-27"], "Daily");
    engine
        .dispatch(Command::DeleteQuickNote(id), at(50))
        .unwrap();
    assert!(!engine.snapshot().state.quick_notes.contains_key(&id));
    engine.dispatch(Command::DeleteAll, at(50)).unwrap();
    assert!(engine.snapshot().state.quick_notes.is_empty());
    assert!(engine.snapshot().state.daily_logs.is_empty());
}

#[test]
fn quick_notes_round_trip_backup_and_old_payloads_default_empty() {
    let directory = tempfile::tempdir().unwrap();
    let db = directory.path().join("pomy.db");
    let backup = directory.path().join("backup.json");
    let mut engine = Engine::open(&db).unwrap();
    let id = Uuid::new_v4();
    engine
        .dispatch(
            Command::SaveQuickNote {
                id,
                markdown: "Backup me".into(),
                edit_id: None,
            },
            at(20),
        )
        .unwrap();
    engine
        .dispatch(Command::ExportBackup(backup.clone()), at(20))
        .unwrap();
    let mut json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&backup).unwrap()).unwrap();
    assert_eq!(
        json["state"]["quick_notes"][id.to_string()]["markdown"],
        "Backup me"
    );
    engine.dispatch(Command::DeleteAll, at(30)).unwrap();
    engine
        .dispatch(Command::RestoreBackup(backup), at(30))
        .unwrap();
    assert_eq!(
        engine.snapshot().state.quick_notes[&id].markdown,
        "Backup me"
    );

    let mut legacy_state = serde_json::to_value(pomy_core::AppState::default()).unwrap();
    legacy_state.as_object_mut().unwrap().remove("quick_notes");
    let loaded: pomy_core::AppState = serde_json::from_value(legacy_state.clone()).unwrap();
    assert!(loaded.quick_notes.is_empty());
    json["state"] = legacy_state;
    let legacy = directory.path().join("legacy.json");
    std::fs::write(&legacy, json.to_string()).unwrap();
    engine
        .dispatch(Command::RestoreBackup(legacy), at(40))
        .unwrap();
    assert!(engine.snapshot().state.quick_notes.is_empty());
}

#[test]
fn note_edit_receipt_waits_for_commit_and_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let id = Uuid::new_v4();
    let edit_id = Uuid::new_v4();
    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_note BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture note failure'); END;").unwrap();
    assert!(
        engine
            .dispatch(
                Command::SaveQuickNote {
                    id,
                    markdown: "Retry".into(),
                    edit_id: Some(edit_id)
                },
                at(20)
            )
            .is_err()
    );
    assert_eq!(engine.snapshot().saved_note_edit, None);
    assert!(engine.snapshot().error.is_some());
    drop(fixture);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TRIGGER refuse_note;")
        .unwrap();
    engine.dispatch(Command::RetrySave, at(30)).unwrap();
    assert_eq!(engine.snapshot().saved_note_edit, Some(edit_id));
    assert_eq!(engine.snapshot().state.quick_notes[&id].markdown, "Retry");
}
