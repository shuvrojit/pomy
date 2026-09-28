use pomy::{Command, Engine};
use pomy_core::{ApplicationLabels, Preferences, Stamp};

const NOW: Stamp = Stamp {
    continuous_ms: None,
    monotonic_ms: 0,
    unix_ms: 0,
};

#[test]
fn application_classes_and_tags_survive_settings_reopen_and_backup_restore() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let backup = directory.path().join("backup.json");
    let mut engine = Engine::open(&path).unwrap();
    let labels = ApplicationLabels::new(
        " Work ",
        vec![" rust ".into(), "Rust".into(), "planning".into()],
    )
    .unwrap();
    assert_eq!(labels.class.as_deref(), Some("Work"));
    assert_eq!(labels.tags, vec!["planning", "rust"]);
    engine
        .dispatch(
            Command::SetApplicationLabels {
                application: "Editor".into(),
                labels: labels.clone(),
            },
            NOW,
        )
        .unwrap();
    engine
        .dispatch(
            Command::SaveSettings {
                preferences: Preferences {
                    sound: false,
                    ..Default::default()
                },
                schedule: None,
            },
            NOW,
        )
        .unwrap();
    engine
        .dispatch(Command::ExportBackup(backup.clone()), NOW)
        .unwrap();
    drop(engine);
    let mut engine = Engine::open(&path).unwrap();
    assert_eq!(
        engine.snapshot().state.application_labels.get("Editor"),
        Some(&labels)
    );
    engine.dispatch(Command::DeleteHistory, NOW).unwrap();
    assert_eq!(
        engine.snapshot().state.application_labels.get("Editor"),
        Some(&labels)
    );
    engine.dispatch(Command::DeleteAll, NOW).unwrap();
    assert!(engine.snapshot().state.application_labels.is_empty());
    engine
        .dispatch(Command::RestoreBackup(backup), NOW)
        .unwrap();
    assert_eq!(
        engine.snapshot().state.application_labels.get("Editor"),
        Some(&labels)
    );
    engine
        .dispatch(
            Command::SetApplicationLabels {
                application: "Editor".into(),
                labels: ApplicationLabels::default(),
            },
            NOW,
        )
        .unwrap();
    assert!(engine.snapshot().state.application_labels.is_empty());
    drop(engine);
    assert!(
        Engine::open(path)
            .unwrap()
            .snapshot()
            .state
            .application_labels
            .is_empty()
    );
}

#[test]
fn invalid_labels_leave_existing_labels_unchanged_and_failed_writes_can_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    let old = ApplicationLabels::new("Study", vec!["reading".into()]).unwrap();
    engine
        .dispatch(
            Command::SetApplicationLabels {
                application: "Editor".into(),
                labels: old.clone(),
            },
            NOW,
        )
        .unwrap();
    let invalid = ApplicationLabels {
        class: Some("x".repeat(81)),
        tags: vec![],
    };
    assert!(
        engine
            .dispatch(
                Command::SetApplicationLabels {
                    application: "Editor".into(),
                    labels: invalid
                },
                NOW
            )
            .is_err()
    );
    assert_eq!(
        engine.snapshot().state.application_labels.get("Editor"),
        Some(&old)
    );
    assert_eq!(
        pomy_storage::Store::open(&path)
            .unwrap()
            .load()
            .unwrap()
            .application_labels
            .get("Editor"),
        Some(&old)
    );
    engine.dispatch(Command::RetrySave, NOW).unwrap();

    let fixture = rusqlite::Connection::open(&path).unwrap();
    fixture.execute_batch("CREATE TRIGGER refuse_labels BEFORE UPDATE ON app_state BEGIN SELECT RAISE(ABORT, 'fixture labels failure'); END;").unwrap();
    let updated = ApplicationLabels::new("Work", vec!["coding".into()]).unwrap();
    assert!(
        engine
            .dispatch(
                Command::SetApplicationLabels {
                    application: "Editor".into(),
                    labels: updated.clone()
                },
                NOW
            )
            .is_err()
    );
    assert_eq!(
        engine.snapshot().state.application_labels.get("Editor"),
        Some(&updated)
    );
    assert!(engine.snapshot().error.is_some());
    assert_eq!(
        pomy_storage::Store::open(&path)
            .unwrap()
            .load()
            .unwrap()
            .application_labels
            .get("Editor"),
        Some(&old)
    );
    fixture.execute_batch("DROP TRIGGER refuse_labels").unwrap();
    engine.dispatch(Command::RetrySave, NOW).unwrap();
    assert!(engine.snapshot().error.is_none());
    assert_eq!(
        pomy_storage::Store::open(&path)
            .unwrap()
            .load()
            .unwrap()
            .application_labels
            .get("Editor"),
        Some(&updated)
    );
}
