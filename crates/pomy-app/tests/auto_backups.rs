use pomy::{Command, Engine};
use pomy_core::{AutoBackupSettings, Stamp};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: seconds * 1_000,
        unix_ms: 1_700_000_000_000 + seconds as i64 * 1_000,
    }
}

fn enable(engine: &mut Engine, folder: &std::path::Path, interval_minutes: u32) {
    let mut preferences = engine.snapshot().state.preferences;
    preferences.auto_backup = AutoBackupSettings {
        enabled: true,
        directory: folder.to_string_lossy().into_owned(),
        interval_minutes,
    };
    engine
        .dispatch(Command::Preferences(preferences), at(0))
        .unwrap();
}

fn wait_for_backup(
    engine: &mut Engine,
    second: u64,
    folder: &std::path::Path,
) -> Vec<std::path::PathBuf> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        engine.tick(at(second), None).unwrap();
        let files: Vec<_> = fs::read_dir(folder)
            .unwrap_or_else(|_| fs::read_dir(folder.parent().unwrap()).unwrap())
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
                    && path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("pomy-backup-")
            })
            .collect();
        let status = engine.snapshot().auto_backup;
        if !files.is_empty() && status.last_success.is_some() && !status.in_progress {
            return files;
        }
        assert!(
            Instant::now() < deadline,
            "automatic backup worker did not finish"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_count(
    engine: &mut Engine,
    second: u64,
    folder: &std::path::Path,
    count: usize,
) -> Vec<std::path::PathBuf> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        engine.tick(at(second), None).unwrap();
        let files: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("pomy-backup-")
            })
            .collect();
        let status = engine.snapshot().auto_backup;
        if files.len() >= count && status.last_success.is_some() && !status.in_progress {
            return files;
        }
        assert!(
            Instant::now() < deadline,
            "expected {count} backups, found {}",
            files.len()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn enabling_writes_restorable_json_and_restart_preserves_interval_schedule() {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("pomy.db");
    let folder = root.path().join("backups");
    let mut engine = Engine::open(&database).unwrap();
    engine
        .dispatch(Command::AddBoard("Projects".into()), at(0))
        .unwrap();
    enable(&mut engine, &folder, 60);
    let files = wait_for_backup(&mut engine, 1, &folder);
    assert_eq!(files.len(), 1);
    let backup: serde_json::Value = serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(backup["version"], 2);
    assert_eq!(backup["usage"], serde_json::json!([]));
    assert_eq!(backup["state"]["boards"]["boards"][0]["name"], "Projects");
    let status = engine.snapshot().auto_backup;
    assert!(status.last_success.is_some());
    assert!(status.next_due.is_some());
    let restore_path = root.path().join("restored.db");
    let mut restored = Engine::open(&restore_path).unwrap();
    restored
        .dispatch(Command::RestoreBackup(files[0].clone()), at(0))
        .unwrap();
    assert_eq!(restored.snapshot().state.boards.boards[0].name, "Projects");
    drop(restored);
    drop(engine);

    let mut recovered = Engine::open(&database).unwrap();
    recovered.tick(at(2), None).unwrap();
    thread::sleep(Duration::from_millis(40));
    recovered.tick(at(3), None).unwrap();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
    assert!(recovered.snapshot().auto_backup.last_success.is_some());
}

#[test]
fn overdue_schedule_catches_up_once_and_folder_failure_does_not_stop_timer() {
    let root = tempfile::tempdir().unwrap();
    let database = root.path().join("pomy.db");
    let folder = root.path().join("backups");
    let mut engine = Engine::open(&database).unwrap();
    enable(&mut engine, &folder, 1);
    wait_for_backup(&mut engine, 1, &folder);
    drop(engine);

    let mut recovered = Engine::open(&database).unwrap();
    recovered.tick(at(3_700), None).unwrap();
    let files = wait_for_count(&mut recovered, 3_700, &folder, 2);
    assert_eq!(files.len(), 2);
    drop(recovered);

    let blocker = root.path().join("is-a-file");
    fs::write(&blocker, b"x").unwrap();
    let mut engine = Engine::open(root.path().join("other.db")).unwrap();
    enable(&mut engine, &blocker, 1);
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.tick(at(1), None).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while engine.snapshot().auto_backup.error.is_none() {
        engine.tick(at(2), None).unwrap();
        assert!(Instant::now() < deadline, "Folder failure was not reported");
        thread::sleep(Duration::from_millis(5));
    }
    let status = engine.snapshot().auto_backup;
    assert!(status.error.is_some());
    assert_eq!(
        engine.snapshot().state.timer.phase(),
        pomy_core::Phase::Running
    );
    assert!(status.next_due.is_some());
    fs::remove_file(&blocker).unwrap();
    for second in 3..=61 {
        engine.tick(at(second), None).unwrap();
    }
    assert!(
        !blocker.exists(),
        "No new write should be attempted before the retry time"
    );
    let recovered_files = wait_for_backup(&mut engine, 62, &blocker);
    assert_eq!(recovered_files.len(), 1);
    assert_eq!(
        engine.snapshot().state.timer.phase(),
        pomy_core::Phase::Running
    );
}

#[test]
fn changing_the_interval_and_folder_or_disabling_backups_applies_to_the_next_run() {
    let root = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(root.path().join("pomy.db")).unwrap();
    let first = root.path().join("first");
    let second = root.path().join("second");
    enable(&mut engine, &first, 60);
    wait_for_backup(&mut engine, 1, &first);
    let mut prefs = engine.snapshot().state.preferences;
    prefs.auto_backup.interval_minutes = 1;
    engine
        .dispatch(Command::Preferences(prefs.clone()), at(30))
        .unwrap();
    engine.tick(at(60), None).unwrap();
    assert!(
        !engine.snapshot().auto_backup.in_progress,
        "The shortened interval is still measured from the previous success"
    );
    assert_eq!(wait_for_count(&mut engine, 61, &first, 2).len(), 2);
    prefs.auto_backup.enabled = false;
    engine
        .dispatch(Command::Preferences(prefs.clone()), at(62))
        .unwrap();
    engine.tick(at(62), None).unwrap();
    engine.tick(at(600), None).unwrap();
    assert!(!engine.snapshot().auto_backup.in_progress);
    assert!(engine.snapshot().auto_backup.next_due.is_none());
    assert_eq!(fs::read_dir(&first).unwrap().count(), 2);
    prefs.auto_backup.enabled = true;
    prefs.auto_backup.directory = second.to_string_lossy().into_owned();
    engine
        .dispatch(Command::Preferences(prefs), at(601))
        .unwrap();
    assert_eq!(wait_for_backup(&mut engine, 601, &second).len(), 1);
    assert_eq!(
        fs::read_dir(&first).unwrap().count(),
        2,
        "Changing folders must keep earlier backups"
    );
}

#[test]
fn disabling_then_reenabling_between_ticks_starts_a_new_backup_even_after_restart() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pomy.db");
    let folder = root.path().join("backups");
    let mut engine = Engine::open(&path).unwrap();
    enable(&mut engine, &folder, 60);
    wait_for_backup(&mut engine, 1, &folder);
    let mut prefs = engine.snapshot().state.preferences;
    prefs.auto_backup.enabled = false;
    engine
        .dispatch(Command::Preferences(prefs.clone()), at(2))
        .unwrap();
    drop(engine);
    let mut engine = Engine::open(&path).unwrap();
    prefs.auto_backup.enabled = true;
    engine.dispatch(Command::Preferences(prefs), at(3)).unwrap();
    engine.tick(at(3), None).unwrap();
    assert!(
        engine.snapshot().auto_backup.in_progress,
        "Enabling must create a first backup even before the next regular tick"
    );
    assert_eq!(wait_for_count(&mut engine, 3, &folder, 2).len(), 2);
}
