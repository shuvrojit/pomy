use pomy::{Command, DesktopAction, DesktopStatus, Engine};
use pomy_core::{Phase, Preferences, Stamp};
use pomy_platform::Capability;

#[test]
fn desktop_controls_never_hide_a_window_without_a_working_tray() {
    let prefs = Preferences::default();
    let mut status = DesktopStatus::default();
    assert!(!status.can_hide_window(&prefs));
    status.tray = Capability::Available;
    assert!(status.can_hide_window(&prefs));
    status.tray = Capability::Unavailable("Tray host disconnected".into());
    assert!(!status.can_hide_window(&prefs));
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    engine
        .dispatch(
            DesktopAction::Toggle.command().unwrap(),
            Stamp {
                monotonic_ms: 0,
                unix_ms: 0,
            },
        )
        .unwrap();
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Running);
    assert!(DesktopAction::Show.command().is_none());
    assert!(matches!(
        DesktopAction::Finish.command(),
        Some(Command::Finish)
    ));
}
