use pomy::{Command, Engine};
use pomy_core::{HistoryQuery, Stamp};

#[test]
fn portable_exports_restore_projects_and_history_after_a_reset() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 1_000,
    };
    engine
        .dispatch(Command::AddBoard("Writing".into()), now)
        .unwrap();
    engine.dispatch(Command::Start, now).unwrap();
    let later = Stamp {
        continuous_ms: None,
        monotonic_ms: 2_000,
        unix_ms: 3_000,
    };
    engine.dispatch(Command::Finish, later).unwrap();
    let backup = directory.path().join("backup.json");
    let csv = directory.path().join("history.csv");
    engine
        .dispatch(Command::ExportBackup(backup.clone()), later)
        .unwrap();
    engine
        .dispatch(
            Command::ExportCsv {
                path: csv.clone(),
                query: HistoryQuery::default(),
            },
            later,
        )
        .unwrap();
    let records = csv::Reader::from_path(csv)
        .unwrap()
        .records()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(&records[0][8], "2000");
    engine.dispatch(Command::DeleteAll, later).unwrap();
    assert!(engine.snapshot().state.boards.boards.is_empty());
    engine
        .dispatch(Command::RestoreBackup(backup), later)
        .unwrap();
    assert_eq!(engine.snapshot().state.boards.boards[0].name, "Writing");
    assert_eq!(engine.snapshot().history[0].duration_ms, 2_000);
    assert!(
        engine
            .snapshot()
            .notice
            .unwrap()
            .contains("Previous data saved")
    );
    engine.dispatch(Command::DeleteHistory, later).unwrap();
    assert!(engine.snapshot().history.is_empty());
    assert_eq!(engine.snapshot().state.boards.boards.len(), 1);
}
