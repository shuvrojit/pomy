# Performance checks

## Monthly Analytics optimization — 2026-09-30

**Settled large-workspace monthly frames now fit the 16.67 ms CPU budget.**
Two full release batches measured the following ranges with animations enabled:

| View | Before median / p95, ms | After median / p95, ms |
|---|---:|---:|
| Analytics day | 11.59–12.83 / 15.97–16.06 | 1.16–1.74 / 1.72–4.66 |
| Analytics month, top | 42.66–47.60 / 48.12–67.56 | **1.22–2.17 / 2.16–2.87** |
| Analytics month, bottom | Not previously measured | **1.29–2.40 / 2.10–5.85** |

The viewport was 1280×900, with the same September 30 fixture sizes as the check
below: 1,200 stored sessions and 420 selected monthly sessions in the large case.
Each case uses 30 warmup and 180 measured frames. All 16 monthly comparisons
(two batches × two dataset sizes × two motion settings × two scroll positions)
passed the 16.67 ms p95 check. These are CPU frame costs, excluding GPU,
compositor, accessibility-tree generation, and IO; they are not measured FPS.
Compilation finished before either batch, and the native check ran afterward.

The shared host remained noisy: the second batch was slower even on unchanged
pages (large Activity month median 9.50 → 18.65 ms with animations). Both batches
and all outliers are retained. **Initial month selection still took 76–155 ms at
its slowest frame** across the large-workspace cases, including cache rebuilding
and the first complete row measurement. The optimization addresses repeated
frame work; it does not eliminate that initial layout cost.

Analytics now retains filtered sessions, summary totals, chart buckets, monthly
calendar totals, and per-task durations until their inputs change. Application
filter choices reuse the same history revision. Restoring a backup with the same
number of sessions still invalidates the cache, as do new manual entries, history
deletion, filter changes, and distraction-rule edits.

Session, task, and break rows reuse their measured space outside the viewport.
The first layout measures all rows so scrolling retains accurate content height;
visible rows continue to update their expansion state and controls. Resizing,
scale/theme changes, and task metadata changes invalidate those measurements.
Keyboard traversal registers all rows, and an active accessibility tree retains
the full layout. The CPU benchmark excludes accessibility-tree generation, so its
visible-row gains should not be extrapolated to that fallback.

A native deep-scroll check also exposed accumulated horizontal overflow in
activity rows: their width calculation reserved a fixed 8-pixel gap while the
layout used a different spacing. The calculation now uses the actual spacing.
The public UI regression checks duration visibility, expanded records, collapse
and expansion, scrolling back to the top, and resizing under both motion settings.

The benchmark now records month-selection frames separately and measures the
bottom of the monthly timeline as well as the top. Its JSON retains all samples.
Cache rebuilds and initial row measurement remain one-time work on data/filter or
layout changes; steady-state results do not imply every first frame fits 16.67 ms.

Validation: 206 workspace tests passed (the environment-specific Wayland test
remains ignored), strict workspace/all-target Clippy and formatting passed. A
private native Sway check used a disposable copy of the large fixture; screenshots
cover the monthly chart, bottom-of-month sessions, and a 760×560 window.

Raw evidence: `artifacts/analytics-optimization-20260930/{ui.json,ui-repeat.json,metadata.json}`
and `native-month*.png`. Smoke reports in that directory are diagnostic only and
are excluded from these results. The public runner is
[ui_benchmark.rs](../crates/pomy-app/examples/ui_benchmark.rs).

Measured application SHA-256:
`a13eb485a9b75e521be48e4ca1df66e64e94ff5ebba9ba8627ff3a10d1f3b946`.
Benchmark SHA-256:
`f9ea21ba90e3acdfc94bf6adcd85430a240743ac78efb8a144b023627c757b2f`.

## Before the Analytics optimization — 2026-09-30

**Monthly Analytics was the main optimization priority in this check.** With the large synthetic
workspace and animations enabled, two full CPU batches measured **42.66–47.60 ms
median / 48.12–67.56 ms p95 per frame**. Both exceed the 16.67 ms CPU budget for
60 FPS, before GPU work. Day Analytics is near that budget. Timer, Boards, Activity,
Logger, Notes, and Settings remained below it at p95 in every measured condition.

This check measured revision `783d8f9a00ccd4cae683a184280ecb896cd05385`, including
manual task time and the timer continuity fix. The native executable matches the
installed Pomy binary. Application code was unchanged by this check.

### Method and CPU results

The same Linux host, Rust 1.96.0, release profile, 1280×900 viewport, and synthetic
workspace sizes from the baseline below were used. Compilation, two full CPU
batches, and six native trials ran sequentially. No real user database was opened.
Each CPU batch contains 30 warmup and 180 measured frames per case, with 20 repeated
transitions per destination. Across both batches, all 960 transition runs settled
at 13 frames with animations or 4 with reduced motion; the destination assertions
passed. No unbounded repaint loop appeared in those navigation cases.

The following ranges cover the two batches for the large workspace, animations on:

| Page / period | Median CPU frame, ms | p95 CPU frame, ms |
|---|---:|---:|
| Timer | 0.23 | 0.52–0.55 |
| Boards | 1.39–1.47 | 1.99–2.51 |
| Analytics — day | 11.59–12.83 | 15.97–16.06 |
| Analytics — month | **42.66–47.60** | **48.12–67.56** |
| Activity — day | 5.64–5.73 | 8.31–9.39 |
| Activity — month | 7.56–7.96 | 10.72–12.12 |
| Logger | 0.31–0.36 | 0.60–0.66 |
| Notes | 5.00 | 6.74–6.82 |
| Settings | 0.44–0.63 | 0.70–1.14 |

Monthly Analytics UI construction alone took 42.11–46.94 ms median; snapshot
cloning took 0.16 ms and tessellation 0.32–0.34 ms. The small workspace's monthly
Analytics measured 9.93–9.96 ms median / 13.58–13.85 ms p95 with animations on.

There was substantial timing variation. Large monthly Analytics with reduced
motion measured 52.00 ms median / 104.36 ms p95 in the first batch and
42.09 / 48.73 ms in the repeat. Large day Analytics with reduced motion reached
22.83 ms p95 in the first batch. Warm Engine open-and-drop medians were 92.68 and
58.96 ms for the large workspace, and 7.05 ms for the small workspace in both
batches. All samples are retained; no outliers were removed.

The shared host's load, CPU frequency, and temperature remain uncontrolled. The
September 30 month selection also contains 120 small-workspace sessions and 420
large-workspace sessions, compared with 112 and 392 on September 28. These runs
confirm the existing Analytics bottleneck; they do not establish a performance
regression caused by any intervening code change or by the motion setting.

### Native results

Six private headless Sway trials completed, three per motion setting, using software
OpenGL and the large fixture with activity recording enabled. All 18 phases ran
for approximately eight seconds with at least 33 process-stat samples. Values below
are medians across trials. CPU percentages use one core = 100%; RSS includes shared
resident pages and graphics allocations, rather than measuring only the Rust heap.

| Measurement | Animations on | Reduced motion |
|---|---:|---:|
| Spawn to mapped window | 0.213 s | 0.216 s |
| Foreground idle CPU | 15.87% | 20.37% |
| Navigation CPU | 140.98% | 136.85% |
| Hidden idle CPU | 1.12% | 1.12% |
| Foreground idle RSS | 153.93 MiB | 156.20 MiB |
| Navigation RSS | 161.08 MiB | 162.29 MiB |
| Hidden idle RSS | 163.11 MiB | 163.61 MiB |

The first trial mapped in 0.725 seconds; the remaining trials ranged from about
0.21 to 0.32 seconds. The maximum lifetime RSS high-water mark was 170.68 MiB.
All six instances hid, reopened, and quit normally; the final two navigation
screenshots were inspected and show Timer selected. These short software-rendered
trials do not measure hardware-GPU FPS, cold-disk startup, or long-term memory growth.
The foreground CPU difference between motion conditions is not a causal result.

### Prioritized follow-up

The measured component cost supports focusing on Analytics UI construction. Source
inspection identifies the following candidates; their individual contributions
have not been isolated by profiling:

1. Render visible session/task rows while preserving expanded sections and scrolling.
   [Details](../crates/pomy-app/src/ui/history/details.rs) currently visits every
   selected session, and [the timeline](../crates/pomy-app/src/ui/history/timeline.rs)
   rebuilds each expanded activity group on every frame.
2. Cache filtered sessions, calendar totals, and task totals until their data or
   filters change. The calendar currently selects history once per day; task totals
   scan selected sessions once per task. In addition,
   [HistoryQuery](../crates/pomy-core/src/history.rs) clones each session's allocations
   and activities before clearing them and constructing the filtered result.
3. Revisit [Activity aggregation](../crates/pomy-app/src/ui/activity/usage.rs) if
   larger histories require it. Its full-history filtering remains below the frame
   budget in this fixture, so it ranks after Analytics. Further idle-CPU tuning
   should be measured on a hardware-rendered desktop before attributing costs to
   polling or redraws; lock detection and continuous activity recording must remain.

Raw evidence is under `artifacts/optimization-check-20260930/`: `ui.json`,
`ui-repeat.json`, `native.json`, `metadata.json`, and `trial-*-navigation.png`.
These local artifacts are ignored by git. Use the reproduction commands below or
in [README](../README.md#build-and-test) with a fresh output/fixture directory.

Measured native executable SHA-256:
`bb6d7eb6d9e536f33c44260abadd1444b571c90b49942311401297c2017e269c`.
CPU benchmark executable SHA-256:
`a60cd02eda70a66bed0b052639d182da95d45aa7d6146f1bc2b3151b93733cc6`.

## Previous benchmark — 2026-09-28

The main measured bottleneck is monthly Analytics with a larger history: **38.75 ms
median / 43.43 ms p95 per CPU frame**. This exceeds the 16.67 ms budget for 60 FPS
before GPU submission or presentation. Day Analytics is close to that budget;
the other measured pages stay below 10 ms at p95.

These are local measurements, not a cross-platform performance guarantee. The app
was not modified to improve the numbers, and no real user database was opened.

### Environment and workloads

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

### CPU frame measurements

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

### Native measurements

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

### Optimization priorities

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

### Reproduce and inspect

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
