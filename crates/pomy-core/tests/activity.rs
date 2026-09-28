use pomy_core::{Activity, Stamp, Timer, TimerSettings};

fn at(seconds: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: seconds * 1_000,
        unix_ms: 100_000 + seconds as i64 * 1_000,
    }
}

#[test]
fn repeated_applications_and_missing_observations_preserve_the_ordered_timeline() {
    let mut timer = Timer::new(TimerSettings::default());
    let editor = Activity::App {
        name: "Editor".into(),
        title: Some("Pomy".into()),
    };
    timer.start(at(0)).unwrap();
    timer.observe(editor.clone(), at(0));
    timer.observe(Activity::Idle, at(2));
    timer.observe(editor.clone(), at(3));
    timer.observe(Activity::Unknown("Permission lost".into()), at(4));
    timer.finish_early(at(5)).unwrap();
    let session = timer.take_finished().remove(0);
    let timeline: Vec<_> = session
        .activities
        .iter()
        .map(|a| (a.activity.clone(), a.duration_ms))
        .collect();
    assert_eq!(
        timeline,
        [
            (editor.clone(), 2_000),
            (Activity::Idle, 1_000),
            (editor, 1_000),
            (Activity::Unknown("Permission lost".into()), 1_000)
        ]
    );
}

#[test]
fn focus_scores_exclude_idle_and_unknown_time_and_report_coverage() {
    use pomy_core::{DistractionRule, Report};
    let rules = vec![DistractionRule::new(None, "browser", "social").unwrap()];
    assert!(DistractionRule::new(None, "[", "").is_err());
    let mut timer = Timer::new(TimerSettings::default());
    timer.start(at(0)).unwrap();
    timer.observe(
        Activity::App {
            name: "Editor".into(),
            title: Some("Pomy".into()),
        },
        at(0),
    );
    timer.observe(
        Activity::App {
            name: "Browser".into(),
            title: Some("Social feed".into()),
        },
        at(2),
    );
    timer.observe(Activity::Idle, at(3));
    timer.observe(
        Activity::App {
            name: "Browser".into(),
            title: None,
        },
        at(4),
    );
    timer.finish_early(at(5)).unwrap();
    let report = Report::from_sessions(&timer.take_finished(), &rules);
    assert_eq!(
        (
            report.focus_ms,
            report.non_distracting_ms,
            report.distracting_ms,
            report.idle_ms,
            report.unknown_ms
        ),
        (5_000, 2_000, 1_000, 1_000, 1_000)
    );
    assert!((report.focus_percent().unwrap() - 66.6666667).abs() < 0.001);
    assert_eq!(report.coverage_percent(), Some(80.0));
    assert_eq!(Report::default().focus_percent(), None);
}
