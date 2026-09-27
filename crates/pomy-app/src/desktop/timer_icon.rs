use pomy_core::{Mode, Phase, Timer};
use std::f32::consts::TAU;

/// Countdown badge for native trays. Minutes round up; the last minute uses seconds.
/// The rim shows remaining session time and a second hand moves only while running.
/// Rendering depends on the timer, never on a separate animation clock.
pub fn tray_icon_rgba(timer: &Timer, size: u32) -> Vec<u8> {
    if timer.phase() == Phase::Completed {
        return raster(size, |x, y| {
            let radius = (x - 16.0).hypot(y - 16.0);
            if radius > 15.5 {
                [0, 0, 0, 0]
            } else if radius >= 13.0 {
                [61, 206, 153, 255]
            } else if ((8.0..15.0).contains(&x) && (y - x - 7.0).abs() < 1.8)
                || ((13.0..24.0).contains(&x) && (y + x - 35.0).abs() < 1.8)
            {
                [255, 255, 255, 255]
            } else {
                [29, 39, 56, 255]
            }
        });
    }
    if !matches!(timer.phase(), Phase::Running | Phase::Paused) {
        return super::icon_rgba(size);
    }
    let seconds = timer.remaining_ms().div_ceil(1000);
    let elapsed = timer.session().map_or(0, |session| session.duration_ms);
    let total = timer.remaining_ms().saturating_add(elapsed).max(1);
    let remaining = timer.remaining_ms() as f32 / total as f32;
    let paused = timer.phase() == Phase::Paused;
    let accent = if paused {
        [246, 188, 83]
    } else {
        match timer.mode() {
            Mode::Focus => [62, 150, 255],
            Mode::ShortBreak => [61, 206, 153],
            Mode::LongBreak => [174, 140, 255],
        }
    };
    let (count, unit) = if seconds < 60 {
        (seconds, [0, 3, 6, 3, 6]) // s
    } else {
        (seconds.div_ceil(60), [0, 0, 7, 7, 5]) // m
    };
    let digits: Vec<_> = count
        .to_string()
        .bytes()
        .map(|byte| DIGITS[(byte - b'0') as usize])
        .collect();
    let scale = (20.0 / (digits.len() * 4 - 1) as f32).min(2.0);
    let text_left = 16.0 - (digits.len() * 4 - 1) as f32 * scale / 2.0;
    let hand = (60 - seconds % 60) as f32 / 60.0 * TAU;
    let hand_x = 16.0 + hand.sin() * 14.0;
    let hand_y = 16.0 - hand.cos() * 14.0;
    raster(size, |x, y| {
        let dx = x - 16.0;
        let dy = y - 16.0;
        let radius = dx.hypot(dy);
        if radius > 15.5 {
            return [0, 0, 0, 0];
        }
        let white = [255, 255, 255, 255];
        if !paused && (x - hand_x).hypot(y - hand_y) < 1.3 {
            return white;
        }
        if radius >= 13.0 {
            let angle = dx.atan2(-dy).rem_euclid(TAU) / TAU;
            return if angle <= remaining {
                [accent[0], accent[1], accent[2], 255]
            } else {
                [67, 76, 92, 255]
            };
        }
        let mark = if paused {
            (10.0..22.0).contains(&y) && ((10.0..14.0).contains(&x) || (18.0..22.0).contains(&x))
        } else {
            digits.iter().enumerate().any(|(index, glyph)| {
                glyph_at(
                    *glyph,
                    (x - text_left) / scale - index as f32 * 4.0,
                    (y - 8.0) / scale,
                )
            }) || glyph_at(unit, x - 14.5, y - 21.0)
        };
        if mark { white } else { [29, 39, 56, 255] }
    })
}

const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

fn glyph_at(glyph: [u8; 5], x: f32, y: f32) -> bool {
    (0.0..3.0).contains(&x)
        && (0.0..5.0).contains(&y)
        && glyph[y as usize] & (1 << (2 - x as u8)) != 0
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
