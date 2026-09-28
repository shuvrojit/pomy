use pomy_core::{
    Activity, FocusTarget, HistoryQuery, PauseReason, Report, Stamp, Timer, TimerSettings,
};
use uuid::Uuid;

fn at(second: u64) -> Stamp {
    Stamp {
        continuous_ms: None,
        monotonic_ms: second * 1000,
        unix_ms: second as i64 * 1000,
    }
}

#[test]
fn range_and_task_filters_clip_intervals_without_counting_paused_time() {
    let board = Uuid::new_v4();
    let task = Uuid::new_v4();
    let mut timer = Timer::new(TimerSettings::default());
    timer.select_target(
        Some(FocusTarget {
            board_id: board,
            task_id: Some(task),
        }),
        at(0),
    );
    timer.start(at(0)).unwrap();
    timer.observe(
        Activity::App {
            name: "Editor".into(),
            title: None,
        },
        at(0),
    );
    timer.pause(at(4), PauseReason::Manual);
    timer.resume(at(10)).unwrap();
    timer.observe(
        Activity::App {
            name: "Browser".into(),
            title: None,
        },
        at(10),
    );
    timer.select_target(None, at(12));
    timer.finish_early(at(14)).unwrap();
    let history = timer.take_finished();
    let query = HistoryQuery {
        start_ms: 2_000,
        end_ms: 13_000,
        board_id: Some(board),
        task_id: Some(task),
        app: None,
    };
    let selected = query.select(&history);
    let report = Report::from_sessions(&selected, &[]);
    assert_eq!(report.focus_ms, 4_000);
    assert_eq!(selected[0].time_for_task(task), 4_000);
    assert_eq!(
        selected[0]
            .activities
            .iter()
            .map(|a| a.duration_ms)
            .collect::<Vec<_>>(),
        vec![2_000, 2_000]
    );
    let browser = HistoryQuery {
        app: Some("Browser".into()),
        ..query
    }
    .select(&history);
    assert_eq!(browser[0].duration_ms, 2_000);
    assert!(
        HistoryQuery {
            start_ms: 4_000,
            end_ms: 10_000,
            ..Default::default()
        }
        .select(&history)
        .is_empty()
    );
}
