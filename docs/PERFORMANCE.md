# Performance benchmark — 2026-09-28

The main measured bottleneck is monthly Analytics with a larger history: **38.75 ms
median / 43.43 ms p95 per CPU frame**. This exceeds the 16.67 ms budget for 60 FPS
before GPU submission or presentation. Day Analytics is close to that budget;
the other measured pages stay below 10 ms at p95.

These are local measurements, not a cross-platform performance guarantee. The app
was not modified to improve the numbers, and no real user database was opened.

## Environment and workloads

- Application revision: `b5233019f3fd47551dd83d40fe3c1a21ce3ca84f`.
- Intel Core i5-6200U, 2 cores / 4 logical CPUs, 11.47 GiB system RAM;
  Linux 6.18.42-1-lts, x86_64.
- Rust 1.96.0; optimized release builds, thin LTO; 1280×900 viewport.
- Compilation and the CPU/native benchmark runs were sequential. No cache dropping,
  CPU governor changes, debugger attachment, or process-memory access was used.
- The shared host's load, CPU frequency, and temperature were not controlled.

| Synthetic workspace | Boards | Tasks / notes | Sessions | Activity intervals | Days / daily logs | Apps |
|---|---:|---:|---:|---:|---:|---:|
| Small | 3 | 30 / 30 | 120 | 3,000 | 30 | 10 |
| Large | 10 | 300 / 300 | 1,200 | 30,000 | 90 | 30 |

Sessions have five application intervals each. Workspaces include Markdown journal
entries, notes, task assignments, and application classes/tags. The native benchmark
uses the large workspace with activity recording enabled and window titles disabled.
Each native trial copies the same fixture before changing only `reduce_motion`.
Calendar-month filters use the local date: on this run the selected month contained
112 small-workspace sessions or 392 large-workspace sessions. Running on a different
date can change calendar-month sample sizes.

## CPU frame measurements

The benchmark calls the public `UiState` interface, supplies real pointer input for
navigation, and asserts the expected destination. Each frame measures a snapshot
clone, egui UI construction, and CPU tessellation separately. It excludes GPU work,
the compositor, accessibility-tree generation, benchmark shape-copy overhead, and
database IO. These timings are **not measured on-screen FPS**.

Each case has 30 warmup frames and 180 measured frames; p95 uses nearest-rank
percentiles with no outlier removal. The clock advances at a simulated 60 Hz.
The cases below are settled frames, so they describe page cost after a transition.

| Page / period | Small, animations on: median / p95 ms | Large, animations on: median / p95 ms | Large, reduced motion: median / p95 ms |
|---|---:|---:|---:|
| Timer | 0.16 / 0.23 | 0.23 / 0.47 | 0.22 / 0.31 |
| Boards | 0.50 / 0.82 | 1.29 / 1.80 | 1.24 / 1.89 |
| Analytics — day | 1.80 / 2.47 | 12.02 / 15.97 | 12.49 / 17.03 |
| Analytics — month | 9.36 / 13.71 | **38.75 / 43.43** | **39.67 / 45.50** |
| Activity — day | 0.84 / 1.54 | 5.34 / 7.76 | 5.33 / 7.71 |
| Activity — month | 1.33 / 2.07 | 7.12 / 9.47 | 7.17 / 9.43 |
| Logger | 0.21 / 0.39 | 0.30 / 0.57 | 0.29 / 0.52 |
| Notes | 0.59 / 0.88 | 4.69 / 6.31 | 4.57 / 6.97 |
| Settings | 0.31 / 0.48 | 0.44 / 0.77 | 0.41 / 0.72 |

Small differences between motion settings are within the scope of run-to-run noise;
there is only one 180-frame batch per settled case. Reduced motion does not remove
the page's underlying aggregation and layout work.

For large monthly Analytics, median component timings are **0.15 ms snapshot clone,
38.27 ms UI construction, and 0.31 ms tessellation**. UI construction is the clear
priority, rather than mesh generation or the snapshot copy.

Twenty repeated transitions per destination requested a median **13 frames with
animations versus 4 with reduced motion**. Both conditions settled; there was no
unbounded repaint loop. This is a demand simulation at 60 Hz, not a measurement of
native animation duration: an overloaded real renderer will produce fewer frames
within the same wall-clock animation interval.

Seven warm-cache Engine open-and-drop samples measured 6.92 ms median for the small
workspace and 58.21 ms for the large one. This includes loading/deserializing records,
recovery/checkpoint work, and connection destruction. It excludes GUI startup.

## Native measurements

Native results are collected separately in private headless Sway with software
OpenGL. Startup is process spawn to Sway reporting the child's mapped window,
polled every 100 ms; it is not first-pixel latency. Three seconds of warmup follow
mapping. Each foreground-idle, navigation, and hidden-idle phase lasts eight seconds.

Only the child Pomy process is sampled: CPU ticks from `/proc/PID/stat`, resident
memory from `VmRSS`, and the lifetime resident high-water mark from `VmHWM`. One CPU
core equals 100%; memory is MiB. Sway, input injection, and screenshot CPU costs are
excluded. Screenshots are taken after timing. Software rendering makes these CPU
figures unsuitable for predicting hardware-GPU utilization.

Six trials completed successfully: three per setting, with the condition order
alternating between pairs. All 18 phase samples lasted approximately eight seconds
and included at least 32 RSS samples. The table reports medians across the three
trials; RSS is the median of each trial's sampled median, not private heap size.

| Measurement | Animations on | Reduced motion |
|---|---:|---:|
| Spawn to mapped window | 0.213 s | 0.212 s |
| Foreground idle CPU | 16.12% | 15.50% |
| Navigation CPU | 160.60% | 147.73% |
| Hidden idle CPU | 1.37% | 1.75% |
| Foreground idle RSS | 208.16 MiB | 207.93 MiB |
| Navigation RSS | 214.88 MiB | 213.73 MiB |
| Hidden idle RSS | 219.70 MiB | 219.07 MiB |

CPU percentages use **one core = 100%**; 160.60% means about 1.61 CPU cores, not
160% of the whole machine. Foreground idle CPU ranged from 14.37–16.75% with
animations and 15.49–15.87% with reduced motion. Hidden CPU ranged from 0.75–1.62%
and 1.37–1.87%, respectively. These short samples include activity recording and
periodic persistence; the hidden phase starts immediately after the window unmaps.

Navigation CPU was about **8% lower with reduced motion** in this scripted workload.
The input sequence visits sidebar destinations and returns to Timer. This is a
description of three local samples per condition, not a statistical confidence
claim or a comparison against a version of Pomy before animations were added.

The maximum observed lifetime RSS high-water mark across trials was **224.23 MiB**.
Closing the window reduced CPU usage but did not consistently reduce RSS. This
short experiment does not establish a memory leak or long-term growth rate.

All six app instances hid, reopened, and quit cleanly. Endpoint screenshots show
the selected Timer page; the CPU harness separately asserts each visited page.
The two short native sanity trials are stored separately and excluded from these
figures. Hardware-GPU frame rate, cold-disk startup, running-timer behavior, and
long-duration memory growth were not measured.

Measured executable SHA-256:
`491ff1e6781c0e632f6071ada502df56024b9c7fedd85a653c2709d2b45c7b51`.
CPU benchmark executable SHA-256:
`49ea3f592c9818cabd675735243fe4307d728e3c567e0a1b649cfafe535e8c50`.

## Optimization priorities

The component timings establish expensive UI construction. Source inspection
suggests these next experiments; their individual contributions have not yet been
profiled or optimized:

1. Render only visible session and task-estimate rows while preserving the expanded
   presentation. `history/details.rs` visits every session and every task, and
   `history/timeline.rs` builds each expanded activity group on every frame.
2. Cache calendar totals, filtered session results, and per-task actual durations
   until data or filters change. The calendar currently selects from history once
   per day, and task totals scan the selected sessions once per task.
3. Apply the same cache/visible-row approach to Activity and long notes lists, then
   rerun these workloads to verify improvements and preserve input behavior.

## Reproduce and inspect

See the commands in [README](../README.md#build-and-test).

- CPU runner: [ui_benchmark.rs](../crates/pomy-app/examples/ui_benchmark.rs).
- Native runner: [benchmark-native.py](../scripts/benchmark-native.py).
- Raw local CPU samples: `artifacts/benchmark-20260928/ui.json`.
- Raw local native trials: `artifacts/benchmark-20260928/native.json`.
- Native navigation evidence: `artifacts/benchmark-20260928/trial-*-navigation.png`.

Artifacts are intentionally ignored by git. `POMY_BENCH_SMOKE=1` runs a short CPU
harness sanity check; its output is explicitly marked as smoke data and must not
be used for performance conclusions. Native `--seconds 2 --repeats 1` is similarly
useful for checking the runner before the full measurement.
