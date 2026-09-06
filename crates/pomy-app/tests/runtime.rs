use pomy::{Command, Runtime};
use pomy_core::Phase;

#[test]
fn background_service_accepts_commands_and_saves_before_shutdown() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let service = Runtime::start(&path, None).unwrap();
    let started = service.request(Command::Start).unwrap();
    assert_eq!(started.state.timer.phase(), Phase::Running);
    let paused = service.request(Command::Pause).unwrap();
    assert_eq!(paused.state.timer.phase(), Phase::Paused);
    service.shutdown().unwrap();
    assert_eq!(
        pomy::Engine::open(&path)
            .unwrap()
            .snapshot()
            .state
            .timer
            .phase(),
        Phase::Paused
    );
}
