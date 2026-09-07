use pomy::{Command, DesktopAction, DesktopStatus, Engine};
use pomy_core::{Phase, Preferences, Stamp};
use pomy_platform::Capability;

#[test]
fn closing_can_keep_pomy_running_even_without_a_tray_host() {
    let mut prefs = Preferences::default();
    let mut status = DesktopStatus::default();
    assert!(
        status.can_hide_window(&prefs),
        "Background operation must not depend on a tray host"
    );
    status.tray = Capability::Available;
    assert!(status.can_hide_window(&prefs));
    status.tray = Capability::Unavailable("Tray host disconnected".into());
    assert!(status.can_hide_window(&prefs));
    prefs.close_to_tray = false;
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

#[cfg(target_os = "linux")]
#[test]
fn login_entry_preserves_paths_with_spaces_and_removes_only_its_own_file() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("config");
    let executable = directory.path().join("My Apps/pomy");
    let data = directory.path().join("focus% reports");
    pomy::install_login_entry(&config, &executable, &data, true).unwrap();
    let path = config.join("autostart/org.pomy.Pomy.desktop");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(&format!(
        "Exec=\"{}\" \"--data-dir\" \"{}\"",
        executable.display(),
        data.display().to_string().replace('%', "%%")
    )));
    let other = config.join("autostart/another.desktop");
    std::fs::write(&other, "another app").unwrap();
    pomy::install_login_entry(&config, &executable, &data, false).unwrap();
    assert!(!path.exists());
    assert!(other.exists());
}

#[test]
fn shortcut_preferences_translate_to_the_portal_spec_and_reject_invalid_keys() {
    assert_eq!(
        pomy::portal_shortcut_trigger("Ctrl+Shift+Space").unwrap(),
        "CTRL+SHIFT+space"
    );
    assert_eq!(
        pomy::portal_shortcut_trigger("Ctrl+Alt+Enter").unwrap(),
        "CTRL+ALT+Return"
    );
    assert_eq!(pomy::portal_shortcut_trigger("Ctrl+K").unwrap(), "CTRL+k");
    assert!(pomy::portal_shortcut_trigger("not a shortcut").is_err());
}
