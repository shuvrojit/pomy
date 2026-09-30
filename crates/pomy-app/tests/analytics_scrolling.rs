//! Exercise pointer scrolling without AccessKit, including the clipped-row path.
use chrono::{Local, TimeZone};
use eframe::egui::{self, Event, PointerButton, Pos2, Vec2};
use pomy::{Engine, Snapshot, UiState};
use pomy_core::{Activity, ActivityInterval, Allocation, AppState, Mode, Session, SessionOutcome};
use uuid::Uuid;

struct View {
    ctx: egui::Context,
    ui: UiState,
    snapshot: Snapshot,
    output: egui::FullOutput,
    size: Vec2,
    time: f64,
}

impl View {
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        self.output = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                assert!(self.ui.show(ui, &self.snapshot).is_empty());
            },
        );
        self.output.textures_delta.clear();
    }
    fn settle(&mut self) {
        for _ in 0..30 {
            self.frame(Vec::new());
        }
    }
    fn label(&self, label: &str) -> Option<Pos2> {
        self.output
            .shapes
            .iter()
            .rev()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if text.galley.text() == label
                        && shape.clip_rect.contains(text.pos + Vec2::splat(4.0)) =>
                {
                    Some(text.pos + Vec2::splat(4.0))
                }
                _ => None,
            })
    }
    fn fully_visible(&self, label: &str) -> bool {
        self.output.shapes.iter().any(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => shape
                .clip_rect
                .contains_rect(egui::Rect::from_min_size(text.pos, text.galley.size())),
            _ => false,
        })
    }

    fn click(&mut self, label: &str) {
        let pos = self
            .label(label)
            .unwrap_or_else(|| panic!("Missing visible control: {label}"));
        for pressed in [true, false] {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        self.settle();
    }
    fn scroll(&mut self, down: bool) {
        self.frame(vec![
            Event::PointerMoved(Pos2::new(self.size.x - 45.0, self.size.y - 45.0)),
            Event::MouseWheel {
                phase: egui::TouchPhase::Move,
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, if down { -1_000_000.0 } else { 1_000_000.0 }),
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        self.settle();
    }
}

#[test]
fn monthly_sessions_remain_reachable_after_scrolling_expanding_and_resizing() {
    for reduce_motion in [true, false] {
        check_scrolling(reduce_motion);
    }
}

fn check_scrolling(reduce_motion: bool) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("pomy.db");
    let mut state = AppState::default();
    state.preferences.reduce_motion = reduce_motion;
    let start = Local
        .from_local_datetime(&Local::now().date_naive().and_hms_opt(0, 0, 0).unwrap())
        .earliest()
        .unwrap()
        .timestamp_millis();
    let sessions: Vec<_> = (0..40)
        .map(|index| {
            let time = start + index * 120_000;
            Session {
                id: Uuid::new_v4(),
                mode: Mode::Focus,
                started_at_ms: time,
                ended_at_ms: Some(time + 60_000),
                duration_ms: 60_000,
                outcome: SessionOutcome::Completed,
                allocations: vec![Allocation {
                    target: None,
                    started_at_ms: time,
                    offset_ms: 0,
                    duration_ms: 60_000,
                }],
                activities: (0..2)
                    .map(|record| ActivityInterval {
                        activity: Activity::App {
                            name: format!("App {index:03}"),
                            title: Some(
                                "A long window title that must keep its duration and time readable"
                                    .into(),
                            ),
                        },
                        target: None,
                        started_at_ms: time + record * 30_000,
                        offset_ms: record as u64 * 30_000,
                        duration_ms: 30_000,
                    })
                    .collect(),
            }
        })
        .collect();
    pomy_storage::Store::open(&path)
        .unwrap()
        .commit(&state, &sessions)
        .unwrap();
    let engine = Engine::open(path).unwrap();
    let mut view = View {
        ctx: egui::Context::default(),
        ui: UiState::default(),
        snapshot: engine.snapshot(),
        output: Default::default(),
        size: Vec2::new(1280.0, 900.0),
        time: 0.0,
    };
    view.settle();
    view.click("History");
    view.click("Month");
    view.scroll(true);
    assert!(view.label("No breaks in this date range.").is_some());
    assert!(view.label("App 000").is_some());
    assert!(
        view.fully_visible("1 min"),
        "Session duration must remain visible at the right edge"
    );
    view.click("Show individual records");
    assert!(view.label("00:00:00–00:00:30 · 30 s").is_some());
    view.size = Vec2::new(760.0, 560.0);
    view.settle();
    view.scroll(true);
    assert!(view.label("App 000").is_some());
    assert!(view.label("00:00:00–00:00:30 · 30 s").is_some());
    assert!(view.fully_visible("1 min"));
    view.scroll(false);
    assert!(view.label("Analytics").is_some());
    view.scroll(true);
    assert!(view.label("App 000").is_some());
    let header = format!("{} · 00:00 · Completed", Local::now().format("%a %d %b"));
    view.click(&header);
    assert!(view.label("App 000").is_none());
    view.click(&header);
    view.scroll(true);
    assert!(view.label("App 000").is_some());
    assert!(view.label("00:00:00–00:00:30 · 30 s").is_some());
}
