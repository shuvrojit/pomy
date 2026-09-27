use pomy_core::{Mode, Phase, Timer};
use std::f32::consts::TAU;

/// A filled progress pie for active sessions, or the Pomy icon when idle.
/// Color shows remaining time; the muted slice shows elapsed time.
/// Rendering depends only on session progress and state, never an animation clock.
pub fn tray_icon_rgba(timer: &Timer, size: u32) -> Vec<u8> {
    if !matches!(timer.phase(), Phase::Running | Phase::Paused) {
        return super::icon_rgba(size);
    }
    let elapsed = timer.session().map_or(0, |session| session.duration_ms);
    let total = timer.remaining_ms().saturating_add(elapsed).max(1);
    let sweep = timer.remaining_ms() as f32 / total as f32 * TAU;
    let accent = if timer.phase() == Phase::Paused {
        [246, 188, 83]
    } else {
        match timer.mode() {
            Mode::Focus => [62, 150, 255],
            Mode::ShortBreak => [61, 206, 153],
            Mode::LongBreak => [174, 140, 255],
        }
    };
    raster(size, |x, y| {
        let dx = x - 16.0;
        let dy = y - 16.0;
        let radius = dx.hypot(dy);
        if radius > 15.5 {
            return [0, 0, 0, 0];
        }
        let angle = dx.atan2(-dy).rem_euclid(TAU);
        // Cover a subpixel's angular span, including across twelve o'clock.
        // Fractional edge coverage keeps long sessions moving smoothly even
        // when a second of progress is smaller than one native tray pixel.
        let half_span = 8.0 / size as f32 / radius;
        let covered: f32 = [-TAU, 0.0, TAU]
            .into_iter()
            .map(|offset| {
                ((angle + half_span).min(sweep + offset) - (angle - half_span).max(offset)).max(0.0)
            })
            .sum();
        let remaining = (covered / (2.0 * half_span)).clamp(0.0, 1.0);
        let muted = [67, 76, 92];
        let mut pixel = [0, 0, 0, 255];
        for channel in 0..3 {
            pixel[channel] = (muted[channel] as f32
                + (accent[channel] as f32 - muted[channel] as f32) * remaining)
                .round() as u8;
        }
        pixel
    })
}

// Supersampling keeps the circular edge legible at native 16–32 px tray sizes.
fn raster(size: u32, pixel: impl Fn(f32, f32) -> [u8; 4]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(size as usize * size as usize * 4);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0_u32; 4];
            for sy in 0..2 {
                for sx in 0..2 {
                    let px = (x as f32 + (sx as f32 + 0.5) / 2.0) * 32.0 / size as f32;
                    let py = (y as f32 + (sy as f32 + 0.5) / 2.0) * 32.0 / size as f32;
                    let value = pixel(px, py);
                    for channel in 0..3 {
                        sum[channel] += value[channel] as u32 * value[3] as u32;
                    }
                    sum[3] += value[3] as u32;
                }
            }
            // Native APIs expect straight RGBA, including partially covered edges.
            rgba.extend((0..3).map(|channel| (sum[channel] / sum[3].max(1)) as u8));
            rgba.push((sum[3] / 4) as u8);
        }
    }
    rgba
}
