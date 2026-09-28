//! Seed and verify automatic-backup data in an isolated native smoke directory.
use chrono::Local;
use pomy::{Command, Engine};
use pomy_core::Stamp;
use pomy_storage::Store;
use std::path::PathBuf;

const LOG_TEXT: &str = "# Automatic backup check\n\nThis daily log must survive a restore.\n";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("Usage: auto_backup_fixture <unused-data-directory> [--verify]")?;
    let database = directory.join("pomy.db");
    if std::env::args().nth(2).as_deref() == Some("--verify") {
        verify_backup(&directory)?;
        return Ok(());
    }
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    std::fs::create_dir_all(&directory)?;
    let backup_directory = directory.join("backups");
    let mut engine = Engine::open(&database)?;
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine.dispatch(Command::AddBoard("Backup project".into()), now)?;
    let board = engine.snapshot().state.boards.boards[0].id;
    engine.dispatch(
        Command::AddTask {
            board,
            title: "Write the project brief".into(),
        },
        now,
    )?;
    let task = engine
        .snapshot()
        .state
        .boards
        .tasks
        .values()
        .find(|task| task.title == "Write the project brief")
        .ok_or("Fixture task was not created")?
        .id;
    let today = Local::now().date_naive();
    let markdown =
        format!("{LOG_TEXT}\nRemember: [@Write the project brief](pomy://task/{task})\n");
    engine.dispatch(
        Command::SaveDailyLog {
            date: today.to_string(),
            edit_id: None,
            markdown,
        },
        now,
    )?;
    let mut preferences = engine.snapshot().state.preferences;
    preferences.theme = pomy_core::Theme::Dark;
    preferences.auto_backup.enabled = true;
    preferences.auto_backup.directory = backup_directory.to_string_lossy().into_owned();
    preferences.auto_backup.interval_minutes = 360;
    engine.dispatch(Command::Preferences(preferences), now)?;
    Ok(())
}

fn verify_backup(directory: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let backup_directory = directory.join("backups");
    let mut backups: Vec<_> = std::fs::read_dir(&backup_directory)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("pomy-backup-") && name.ends_with(".json"))
        })
        .collect();
    backups.sort_by_key(|path| {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    let backup = backups
        .last()
        .ok_or("Automatic backup file was not created")?;
    let restore_directory = directory.join("restore-check");
    std::fs::create_dir(&restore_directory)?;
    let mut restored = Store::open(restore_directory.join("restored.db"))?;
    let json = std::fs::read_to_string(backup)?;
    restored.restore_json(&json)?;
    let state = restored.load()?;
    if !state.preferences.auto_backup.enabled
        || state.preferences.auto_backup.directory != backup_directory.to_string_lossy()
        || state.preferences.auto_backup.interval_minutes != 360
    {
        return Err("Automatic backup preferences did not survive restoration".into());
    }
    if !state
        .boards
        .boards
        .iter()
        .any(|board| board.name == "Backup project")
        || !state
            .boards
            .tasks
            .values()
            .any(|task| task.title == "Write the project brief")
    {
        return Err("Project board or task was missing from the restored backup".into());
    }
    let today = Local::now().date_naive().to_string();
    let log = state
        .daily_logs
        .get(&today)
        .ok_or("Daily log was missing from the restored backup")?;
    if !log.contains("This daily log must survive a restore.") {
        return Err("Daily log contents did not survive restoration".into());
    }
    let task = state
        .boards
        .tasks
        .values()
        .find(|task| task.title == "Write the project brief")
        .ok_or("Restored task missing")?;
    if !log.contains(&format!("pomy://task/{}", task.id)) {
        return Err("Daily log task mention did not survive restoration".into());
    }
    println!(
        "Automatic backup {} restored the project board, task, preferences, and daily log",
        backup.display()
    );
    Ok(())
}
