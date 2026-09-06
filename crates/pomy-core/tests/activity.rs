use pomy_core::{Activity, Stamp, Timer, TimerSettings};

fn at(seconds: u64) -> Stamp {
    Stamp {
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
