use pomy::{Command, DesktopAction, DesktopStatus, Engine};
use pomy_core::{Phase, Preferences, Stamp};
use pomy_platform::Capability;

#[test]
fn tray_countdown_advances_with_the_timer_and_stops_while_paused() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let stamp = |ms| Stamp {
        continuous_ms: None,
        monotonic_ms: ms,
        unix_ms: ms as i64,
    };
    let icon = |engine: &Engine| pomy::tray_icon_rgba(&engine.snapshot().state.timer, 32);
    let ready = icon(&engine);
    engine.dispatch(Command::Start, stamp(0)).unwrap();
    let running = icon(&engine);
    assert_ne!(ready, running, "Starting focus must be visible in the tray");
    engine.tick(stamp(1000), None).unwrap();
    let advanced = icon(&engine);
    assert_ne!(
        running, advanced,
        "The icon must advance every countdown second"
    );
    engine.dispatch(Command::Pause, stamp(1000)).unwrap();
    let paused = icon(&engine);
    assert_ne!(advanced, paused, "Paused focus must have a distinct icon");
    engine.tick(stamp(4000), None).unwrap();
    assert_eq!(paused, icon(&engine), "Paused icons must stay still");
    engine.dispatch(Command::Start, stamp(4000)).unwrap();
    assert_eq!(
        advanced,
        icon(&engine),
        "Resume must preserve countdown progress"
    );
    engine.tick(stamp(5000), None).unwrap();
    assert_ne!(advanced, icon(&engine));
}

#[test]
fn tray_shows_the_pomy_icon_when_ready_or_finished() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let stamp = |ms| Stamp {
        continuous_ms: None,
        monotonic_ms: ms,
        unix_ms: ms as i64,
    };
    let icon = |engine: &Engine| pomy::tray_icon_rgba(&engine.snapshot().state.timer, 32);
    let ready = icon(&engine);
    assert_eq!(ready, pomy::icon_rgba(32));
    engine.dispatch(Command::Start, stamp(0)).unwrap();
    engine.dispatch(Command::Finish, stamp(1000)).unwrap();
    let complete = icon(&engine);
    assert!(ready == complete, "Finishing must restore the Pomy icon");
    engine.tick(stamp(4000), None).unwrap();
    assert_eq!(complete, icon(&engine));
    engine
        .dispatch(Command::Mode(pomy_core::Mode::ShortBreak), stamp(4000))
        .unwrap();
    assert_eq!(ready, icon(&engine), "A ready timer restores the app clock");
    engine.dispatch(Command::Start, stamp(4000)).unwrap();
    assert_ne!(complete, icon(&engine));
}

#[test]
fn tray_progress_is_a_filled_pie_without_numbers_or_symbols() {
    let directory = tempfile::tempdir().unwrap();
    let mut initial = None;
    for minutes in [5, 10] {
        let mut engine = Engine::open(directory.path().join(format!("{minutes}.db"))).unwrap();
        let stamp = |ms| Stamp {
            continuous_ms: None,
            monotonic_ms: ms,
            unix_ms: ms as i64,
        };
        engine
            .dispatch(
                Command::ConfigureTimer(pomy_core::TimerSettings {
                    focus_minutes: minutes,
                    ..Default::default()
                }),
                stamp(0),
            )
            .unwrap();
        engine.dispatch(Command::Start, stamp(0)).unwrap();
        let full = pomy::tray_icon_rgba(&engine.snapshot().state.timer, 32);
        if let Some(initial) = &initial {
            assert!(
                initial == &full,
                "Equal progress must look identical regardless of minutes remaining"
            );
        }
        initial = Some(full);
        let halfway = u64::from(minutes) * 30_000;
        for ms in (5000..=halfway).step_by(5000) {
            engine.tick(stamp(ms), None).unwrap();
        }
        for phase in [Phase::Running, Phase::Paused] {
            if phase == Phase::Paused {
                engine.dispatch(Command::Pause, stamp(halfway)).unwrap();
            }
            for size in [16_usize, 24, 32] {
                let rgba = pomy::tray_icon_rgba(&engine.snapshot().state.timer, size as u32);
                let pixel = |x, y| &rgba[(y * size + x) * 4..(y * size + x + 1) * 4];
                let elapsed = pixel(size / 4, size / 4);
                let remaining = pixel(3 * size / 4, size / 4);
                assert_ne!(
                    elapsed, remaining,
                    "Half time must show two distinct semicircles"
                );
                assert_eq!(elapsed[3], 255);
                assert_eq!(remaining[3], 255);
                assert_eq!(pixel(0, 0)[3], 0, "Outside the pie stays transparent");
                // At half time the entire inner square is filled by the two
                // semicircles, with no hole, text, or pause mark in either half.
                for y in size / 4..3 * size / 4 {
                    for x in size / 4..size / 2 - 1 {
                        assert_eq!(pixel(x, y), elapsed, "Elapsed sector must be a solid fill");
                    }
                    for x in size / 2 + 1..3 * size / 4 {
                        assert_eq!(
                            pixel(x, y),
                            remaining,
                            "Remaining sector must be a solid fill"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn tray_distinguishes_focus_short_break_and_long_break_at_the_same_remaining_time() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let now = Stamp {
        continuous_ms: None,
        monotonic_ms: 0,
        unix_ms: 0,
    };
    engine
        .dispatch(
            Command::ConfigureTimer(pomy_core::TimerSettings {
                focus_minutes: 5,
                short_break_minutes: 5,
                long_break_minutes: 5,
                ..Default::default()
            }),
            now,
        )
        .unwrap();
    let mut frames = Vec::new();
    for mode in [
        pomy_core::Mode::Focus,
        pomy_core::Mode::ShortBreak,
        pomy_core::Mode::LongBreak,
    ] {
        engine.dispatch(Command::Mode(mode), now).unwrap();
        engine.dispatch(Command::Start, now).unwrap();
        frames.push(pomy::tray_icon_rgba(&engine.snapshot().state.timer, 32));
        engine.dispatch(Command::Discard, now).unwrap();
    }
    assert!(
        frames[0] != frames[1],
        "Focus and short break need distinct colors"
    );
    assert!(
        frames[1] != frames[2],
        "Short and long breaks need distinct colors"
    );
    assert!(
        frames[0] != frames[2],
        "Focus and long break need distinct colors"
    );
}

#[test]
fn tray_follows_extensions_expiry_and_automatic_breaks() {
    let directory = tempfile::tempdir().unwrap();
    let mut engine = Engine::open(directory.path().join("pomy.db")).unwrap();
    let stamp = |ms| Stamp {
        continuous_ms: None,
        monotonic_ms: ms,
        unix_ms: ms as i64,
    };
    let icon = |engine: &Engine| pomy::tray_icon_rgba(&engine.snapshot().state.timer, 32);
    let schedule = pomy_core::TimerSettings {
        focus_minutes: 1,
        short_break_minutes: 1,
        ..Default::default()
    };
    engine
        .dispatch(Command::ConfigureTimer(schedule.clone()), stamp(0))
        .unwrap();
    engine.dispatch(Command::Start, stamp(0)).unwrap();
    let one_minute = icon(&engine);
    engine.tick(stamp(1000), None).unwrap();
    let seconds = icon(&engine);
    assert!(
        seconds != one_minute,
        "Elapsed time must reduce the colored portion of the pie"
    );
    engine.dispatch(Command::Extend(5), stamp(1000)).unwrap();
    assert!(
        seconds != icon(&engine),
        "Extending must update the session progress"
    );
    engine.dispatch(Command::Discard, stamp(1000)).unwrap();
    engine.dispatch(Command::Start, stamp(1000)).unwrap();
    assert_eq!(one_minute, icon(&engine), "Discard resets the countdown");
    for ms in (6000..=61000).step_by(5000) {
        engine.tick(stamp(ms), None).unwrap();
    }
    let completed = icon(&engine);
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Completed);
    assert!(completed != one_minute && completed != seconds);
    engine.tick(stamp(62000), None).unwrap();
    assert_eq!(completed, icon(&engine));
    engine
        .dispatch(
            Command::ConfigureTimer(pomy_core::TimerSettings {
                auto_start: true,
                ..schedule
            }),
            stamp(62000),
        )
        .unwrap();
    engine
        .dispatch(Command::Mode(pomy_core::Mode::Focus), stamp(62000))
        .unwrap();
    engine.dispatch(Command::Start, stamp(62000)).unwrap();
    for ms in (67000..=122000).step_by(5000) {
        engine.tick(stamp(ms), None).unwrap();
    }
    assert_eq!(
        engine.snapshot().state.timer.mode(),
        pomy_core::Mode::ShortBreak
    );
    assert_eq!(engine.snapshot().state.timer.phase(), Phase::Running);
    assert!(completed != icon(&engine) && one_minute != icon(&engine));
}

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
                continuous_ms: None,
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
