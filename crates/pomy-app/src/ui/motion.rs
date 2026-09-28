use super::Page;
use eframe::egui::{self, Context, Id};

const TRANSITION_SECONDS: f32 = 0.16;

#[derive(Default)]
pub(super) struct Motion {
    reduced: bool,
    page: Option<Page>,
    page_started: Option<f64>,
}

impl Motion {
    pub(super) fn configure(&mut self, ctx: &Context, reduced: bool) {
        if self.reduced != reduced {
            ctx.clear_animations();
            self.reduced = reduced;
            self.page_started = None;
        }
        ctx.all_styles_mut(|style| {
            style.animation_time = if reduced { 0.0 } else { TRANSITION_SECONDS };
        });
    }

    pub(super) fn page_progress(&mut self, ctx: &Context, page: Page) -> f32 {
        let now = ctx.input(|input| input.time);
        if self.page != Some(page) {
            self.page_started = self.page.and(Some(now));
            self.page = Some(page);
        }
        let progress = if self.reduced {
            1.0
        } else {
            self.page_started.map_or(1.0, |start| {
                ((now - start) as f32 / TRANSITION_SECONDS).clamp(0.0, 1.0)
            })
        };
        if progress < 1.0 {
            ctx.request_repaint();
        } else {
            self.page_started = None;
        }
        egui::emath::easing::cubic_out(progress)
    }
}

/// Animates paint and layout only; never delays commands or changes recorded data.
pub(super) fn amount(ctx: &Context, id: Id, target: bool) -> f32 {
    ctx.animate_bool_with_time_and_easing(
        id,
        target,
        ctx.global_style().animation_time,
        egui::emath::easing::cubic_out,
    )
}

pub(super) fn value(ctx: &Context, id: Id, target: f32) -> f32 {
    let duration = ctx.global_style().animation_time;
    if duration == 0.0 {
        target
    } else {
        ctx.animate_value_with_time(id, target, duration)
    }
}
