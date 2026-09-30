//! Repeatable CPU-side UI benchmark. No GPU, compositor, or real user data.
//! cargo run -p pomy --example ui_benchmark --release --locked -- <results.json>
//! ... -- --fixture <unused-directory> <small|large>
use chrono::{Local, TimeZone};
use eframe::egui::{self, Event, PointerButton, Pos2, Rect, Vec2};
use pomy::{Engine, Snapshot, UiState};
use pomy_core::{
    Activity, ActivityInterval, Allocation, AppState, ApplicationLabels, FocusTarget, Mode,
    QuickNote, Session, SessionOutcome, Theme, UsageInterval,
};
use serde_json::{Value, json};
use std::{hint::black_box, path::Path, time::Instant};
use uuid::Uuid;

fn fixture(directory: &Path, large: bool) -> Result<Value, Box<dyn std::error::Error>> {
    let database = directory.join("pomy.db");
    if database.exists() {
        return Err("Refusing to overwrite an existing database".into());
    }
    std::fs::create_dir_all(directory)?;
    let (boards, tasks, sessions, usages, days, apps) = if large {
        (10, 300, 1200, 30_000, 90, 30)
    } else {
        (3, 30, 120, 3_000, 30, 10)
    };
    let mut state = AppState::default();
    state.preferences.theme = Theme::Dark;
    state.preferences.capture_activity = true;
    state.preferences.capture_titles = false;
    state.preferences.notifications = false;
    state.preferences.sound = false;
    state.preferences.global_shortcut = None;
    let mut targets = Vec::new();
    for board in 0..boards {
        let board_id = state.boards.add_board(&format!("Project {board:02}"))?;
        for task in 0..tasks / boards {
            let task_id = state.boards.add_task(
                board_id,
                &format!("Task {board:02}-{task:03}: implement and review feature"),
            )?;
            targets.push(FocusTarget {
                board_id,
                task_id: Some(task_id),
            });
        }
    }
    for app in 0..apps {
        state.application_labels.insert(
            format!("Application {app:02}"),
            ApplicationLabels::new(
                ["Work", "Study", "Personal"][app % 3],
                vec![format!("tag-{}", app % 5)],
            )?,
        );
    }
    let today = Local::now().date_naive();
    let start = |day: usize| -> i64 {
        Local
            .from_local_datetime(
                &(today - chrono::Duration::days(day as i64))
                    .and_hms_opt(0, 0, 0)
                    .unwrap(),
            )
            .earliest()
            .unwrap()
            .timestamp_millis()
    };
    for day in 0..days {
        state.daily_logs.insert(
            (today - chrono::Duration::days(day as i64)).to_string(),
            format!(
                "# Daily notes\n\n{}",
                "Worked on the project. **Next step:** review and ship.\n\n".repeat(20)
            ),
        );
    }
    for note in 0..tasks {
        state.quick_notes.insert(Uuid::new_v4(), QuickNote {
            markdown: format!("# Note {note}\n\nCapture an idea, follow up on the task, and review the result.\n\n- [ ] Next action"),
            created_at_ms: start(note % days), updated_at_ms: start(note % days),
        });
    }
    let history: Vec<_> = (0..sessions)
        .map(|i| {
            let started_at_ms = start(i % days) + 8 * 3_600_000 + (i / days) as i64 * 30 * 60_000;
            let target = Some(targets[i % targets.len()].clone());
            Session {
                id: Uuid::new_v4(),
                mode: Mode::Focus,
                started_at_ms,
                ended_at_ms: Some(started_at_ms + 1_500_000),
                duration_ms: 1_500_000,
                outcome: SessionOutcome::Completed,
                allocations: vec![Allocation {
                    target: target.clone(),
                    started_at_ms,
                    offset_ms: 0,
                    duration_ms: 1_500_000,
                }],
                activities: (0..5)
                    .map(|j| ActivityInterval {
                        activity: Activity::App {
                            name: format!("Application {:02}", (i + j) % apps),
                            title: None,
                        },
                        target: target.clone(),
                        started_at_ms: started_at_ms + j as i64 * 300_000,
                        offset_ms: j as u64 * 300_000,
                        duration_ms: 300_000,
                    })
                    .collect(),
            }
        })
        .collect();
    let usage: Vec<_> = (0..usages)
        .map(|i| UsageInterval {
            id: Uuid::new_v4(),
            activity: Activity::App {
                name: format!("Application {:02}", (i / days + i) % apps),
                title: None,
            },
            target: (i % 3 != 0).then(|| targets[i % targets.len()].clone()),
            started_at_ms: start(i % days) + 8 * 3_600_000 + (i / days) as i64 * 60_000,
            duration_ms: 60_000,
        })
        .collect();
    state.validate()?;
    for session in &history {
        state.validate_session(session)?;
    }
    for interval in &usage {
        state.validate_usage(interval)?;
    }
    pomy_storage::Store::open(&database)?.commit_with_usage(&state, &history, &usage)?;
    Ok(
        json!({"boards": boards, "tasks": tasks, "sessions": sessions, "usage_intervals": usages,
        "days": days, "applications": apps, "daily_logs": days, "quick_notes": tasks}),
    )
}

#[derive(serde::Serialize)]
struct Frame {
    snapshot_ms: f64,
    ui_ms: f64,
    tessellation_ms: f64,
    total_ms: f64,
    immediate_repaint: bool,
}

struct Bench {
    ctx: egui::Context,
    view: UiState,
    snapshot: Snapshot,
    output: egui::FullOutput,
    clock: f64,
}

impl Bench {
    fn new(snapshot: Snapshot) -> Self {
        let mut bench = Self {
            ctx: egui::Context::default(),
            view: UiState::default(),
            snapshot,
            output: egui::FullOutput::default(),
            clock: 0.0,
        };
        for _ in 0..30 {
            bench.frame(Vec::new());
        }
        bench
    }

    fn frame(&mut self, events: Vec<Event>) -> Frame {
        self.clock += 1.0 / 60.0;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0))),
            time: Some(self.clock),
            predicted_dt: 1.0 / 60.0,
            focused: true,
            events,
            ..Default::default()
        };
        let begin = Instant::now();
        let snapshot = black_box(self.snapshot.clone());
        let cloned = Instant::now();
        let mut output = self.ctx.run_ui(input, |ui| {
            let commands = self.view.show(ui, &snapshot);
            assert!(
                commands.is_empty(),
                "Navigation must not modify benchmark data"
            );
        });
        let built = Instant::now();
        // Retain original text shapes for navigation outside the measured region.
        let shapes = output.shapes.clone();
        let copied = Instant::now();
        black_box(self.ctx.tessellate(shapes, output.pixels_per_point));
        let end = Instant::now();
        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
        let frame = Frame {
            snapshot_ms: ms(begin, cloned),
            ui_ms: ms(cloned, built),
            tessellation_ms: ms(copied, end),
            total_ms: ms(begin, built) + ms(copied, end),
            immediate_repaint: output.viewport_output[&egui::ViewportId::ROOT]
                .repaint_delay
                .is_zero(),
        };
        // No GPU backend: explicitly acknowledge texture uploads outside the CPU timing.
        output.textures_delta.clear();
        self.output = output;
        frame
    }

    fn label_position(&self, label: &str, sidebar: bool) -> Pos2 {
        self.output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.text() == label && (text.pos.x < 232.0) == sidebar =>
                {
                    Some(text.pos + Vec2::new(4.0, 4.0))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Missing benchmark control: {label}"))
    }

    fn click(&mut self, label: &str, sidebar: bool) -> Vec<Frame> {
        let pos = self.label_position(label, sidebar);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let mut frames = vec![
            self.frame(vec![Event::PointerMoved(pos), button(true)]),
            self.frame(vec![button(false)]),
        ];
        while frames.last().unwrap().immediate_repaint {
            assert!(
                frames.len() < 90,
                "Animation must settle instead of continually repainting"
            );
            frames.push(self.frame(Vec::new()));
        }
        frames
    }

    fn scroll(&mut self, down: bool) {
        self.frame(vec![
            Event::PointerMoved(Pos2::new(1200.0, 820.0)),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                delta: Vec2::new(0.0, if down { -1_000_000.0 } else { 1_000_000.0 }),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..30 {
            self.frame(Vec::new());
        }
    }

    fn assert_page(&self, page: &str) {
        let label = match page {
            "Boards" => "WORKSPACE / PROJECTS",
            "History" => "Analytics",
            "Logger" => "Daily journal",
            "Notes" => "Quick notes",
            other => other,
        };
        self.label_position(label, false);
    }
}

fn summary(values: impl IntoIterator<Item = f64>) -> Value {
    let mut values: Vec<f64> = values.into_iter().collect();
    values.sort_by(f64::total_cmp);
    let percentile = |p: f64| values[((values.len() as f64 * p).ceil() as usize).saturating_sub(1)];
    json!({"n": values.len(), "p50": percentile(0.5), "p95": percentile(0.95),
        "max": values.last().unwrap(), "mean": values.iter().sum::<f64>() / values.len() as f64})
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--fixture") {
        if args.len() != 3 || !["small", "large"].contains(&args[2].as_str()) {
            return Err("Usage: ui_benchmark --fixture <unused-directory> <small|large>".into());
        }
        println!("{}", fixture(Path::new(&args[1]), args[2] == "large")?);
        return Ok(());
    }
    if args.len() != 1 {
        return Err("Usage: ui_benchmark <results.json>".into());
    }
    let smoke = std::env::var_os("POMY_BENCH_SMOKE").is_some();
    let warmup_frames = if smoke { 2 } else { 30 };
    let sample_frames = if smoke { 3 } else { 180 };
    let transition_runs = if smoke { 1 } else { 20 };
    let mut results = Vec::new();
    for large in [false, true] {
        let directory = tempfile::tempdir()?;
        let counts = fixture(directory.path(), large)?;
        let mut opens = Vec::new();
        for _ in 0..7 {
            let start = Instant::now();
            black_box(Engine::open(directory.path().join("pomy.db"))?);
            opens.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let engine = Engine::open(directory.path().join("pomy.db"))?;
        let mut modes = Vec::new();
        // Alternate condition order across data sizes to reduce order bias.
        for reduced in if large { [true, false] } else { [false, true] } {
            let mut snapshot = engine.snapshot();
            snapshot.state.preferences.reduce_motion = reduced;
            let mut bench = Bench::new(snapshot);
            let mut pages = Vec::new();
            for page in [
                "Timer", "Boards", "History", "Activity", "Logger", "Notes", "Settings",
            ] {
                bench.click(page, true);
                bench.assert_page(page);
                for period in if ["History", "Activity"].contains(&page) {
                    vec!["Day", "Month"]
                } else {
                    vec!["default"]
                } {
                    let selection_frames = if period != "default" {
                        bench.click(period, false)
                    } else {
                        Vec::new()
                    };
                    bench.frame(vec![Event::PointerGone]);
                    for _ in 0..warmup_frames {
                        bench.frame(Vec::new());
                    }
                    let frames: Vec<_> = (0..sample_frames)
                        .map(|_| bench.frame(Vec::new()))
                        .collect();
                    eprintln!(
                        "{} reduced={reduced} {page}/{period}: {}",
                        if large { "large" } else { "small" },
                        summary(frames.iter().map(|f| f.total_ms))
                    );
                    pages.push(json!({"page": page, "period": period,
                        "total_ms": summary(frames.iter().map(|frame| frame.total_ms)),
                        "snapshot_ms": summary(frames.iter().map(|frame| frame.snapshot_ms)),
                        "ui_ms": summary(frames.iter().map(|frame| frame.ui_ms)),
                        "tessellation_ms": summary(frames.iter().map(|frame| frame.tessellation_ms)),
                        "raw_frames": frames, "selection_frames": selection_frames}));
                    if page == "History" && period == "Month" {
                        bench.scroll(true);
                        bench.label_position("No breaks in this date range.", false);
                        let frames: Vec<_> = (0..sample_frames)
                            .map(|_| bench.frame(Vec::new()))
                            .collect();
                        eprintln!(
                            "{} reduced={reduced} History/Month (bottom): {}",
                            if large { "large" } else { "small" },
                            summary(frames.iter().map(|f| f.total_ms))
                        );
                        pages.push(json!({"page": page, "period": "Month (bottom)",
                            "total_ms": summary(frames.iter().map(|f| f.total_ms)),
                            "snapshot_ms": summary(frames.iter().map(|f| f.snapshot_ms)),
                            "ui_ms": summary(frames.iter().map(|f| f.ui_ms)),
                            "tessellation_ms": summary(frames.iter().map(|f| f.tessellation_ms)),
                            "raw_frames": frames}));
                        bench.scroll(false);
                        bench.assert_page(page);
                    }
                }
            }
            let mut transitions = Vec::new();
            for page in [
                "Boards", "History", "Activity", "Logger", "Notes", "Settings",
            ] {
                let mut runs = Vec::new();
                for _ in 0..transition_runs {
                    bench.click("Timer", true);
                    let frames = bench.click(page, true);
                    bench.assert_page(page);
                    runs.push(json!({"frames": frames.len(), "cpu_work_ms": frames.iter().map(|f| f.total_ms).sum::<f64>(),
                        "slowest_frame_ms": frames.iter().map(|f| f.total_ms).fold(0.0_f64, f64::max)}));
                }
                transitions.push(json!({"page": page, "runs": runs}));
            }
            eprintln!(
                "Measured {} workspace, reduce_motion={reduced}",
                if large { "large" } else { "small" }
            );
            modes.push(
                json!({"reduce_motion": reduced, "pages": pages, "transitions": transitions}),
            );
        }
        results.push(json!({"dataset": if large { "large" } else { "small" }, "counts": counts,
            "warm_engine_open_ms": summary(opens.iter().copied()), "raw_engine_open_ms": opens, "modes": modes}));
    }
    let report = json!({"version": 1, "viewport": [1280, 900], "simulated_hz": 60,
        "profile": if cfg!(debug_assertions) { "debug" } else { "release" },
        "measurement": "Snapshot clone + egui UI + CPU tessellation, excluding GPU, compositor, accessibility tree, shape-copy harness overhead and IO.",
        "warmup_frames": warmup_frames, "sample_frames": sample_frames, "transition_runs": transition_runs, "smoke": smoke,
        "results": results});
    std::fs::write(&args[0], serde_json::to_vec_pretty(&report)?)?;
    eprintln!("Results written to {}", args[0]);
    Ok(())
}
