use pomy::{Command, Engine};
use pomy_core::{Phase, Stamp};

fn at(seconds: u64) -> Stamp {
    Stamp {
        monotonic_ms: seconds * 1_000,
        unix_ms: 1_700_000_000_000 + seconds as i64 * 1_000,
    }
}

#[test]
fn timer_commands_persist_work_and_recover_paused_without_requiring_a_window() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut engine = Engine::open(&path).unwrap();
    engine
        .dispatch(Command::AddBoard("Build".into()), at(0))
        .unwrap();
    engine.dispatch(Command::Start, at(0)).unwrap();
    engine.dispatch(Command::Pause, at(2)).unwrap();
    drop(engine);
    let mut recovered = Engine::open(&path).unwrap();
    assert_eq!(recovered.snapshot().state.timer.phase(), Phase::Paused);
    assert_eq!(recovered.snapshot().state.timer.remaining_ms(), 1_498_000);
    recovered.dispatch(Command::Start, at(10)).unwrap();
    recovered.dispatch(Command::Finish, at(11)).unwrap();
    let snapshot = recovered.snapshot();
    assert_eq!(snapshot.history.len(), 1);
    assert_eq!(snapshot.history[0].duration_ms, 3_000);
    assert_eq!(snapshot.state.boards.boards[0].name, "Build");
}
