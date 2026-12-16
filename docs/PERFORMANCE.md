# Aurora Performance Budgets and Benchmarking

For measured jobs on the 0.9 merge use [qualification](QUALIFICATION_0.9.md). Numbers below belong to their stated runner and revision; they are not a 0.9 comparison or a battery-life measurement.

## 0.4 measurements

See [application testing](APPLICATION_TESTING.md) for per-application raw metrics and the 30-minute fixture. Process RSS shown by the monitor is not the PSS used in the CI resource report. Prior daemon-only and 0.3 desktop numbers are not comparable suite benchmarks.

## Native measurements: not yet available

No DRM/GBM hardware timings, GPU power or native PSS are claimed. The reproduced [merged alpha baseline](https://github.com/Hemansh2633B/Auorora/actions/runs/48780146453) at `d8264fa` is **nested only**: AMD EPYC 7763 (4 vCPUs), Ubuntu 24.04 kernel 7.0.0-1020-azure, llvmpipe LLVM 20.1.2, 1280×800 Xvfb, 2 virtual outputs, 3 clients, 6 surfaces. Compositor / shell / combined PSS 138,091 / 10,114 / 148,205 KiB; 125 s idle at 0.05% / 0.01% CPU with 2 submissions; mixed submit median / p95 13.587 / 34.497 ms (114 frames), first panel pixels 0.376 s. This is a regression baseline, **not** a performance estimate for a real display. Use [the hardware recorder](HARDWARE_VALIDATION.md) for separate native logs and sampling conditions.

## Measured nested desktop preview · 0.1.0-alpha

[Passing run 48774934374](https://github.com/Hemansh2633B/Auorora/actions/runs/48774934374), source `e338c64`, [two host framebuffer captures](https://github.com/Hemansh2633B/Auorora/actions/runs/48774934374/artifacts/16517803864) (Actions artifacts expire). Ubuntu 24.04 debug binaries, Xeon Platinum 8573C, 4 vCPUs, 16,366,484 KiB RAM, kernel `7.0.0-1020-azure`, 1280×800 Xvfb, llvmpipe LLVM 20.1.2. Two 640×800 virtual outputs at scale one, two SHM app clients and a separate shell with four layer roots. Measurements exclude Xvfb, the test driver and ordinary apps. PSS is sampled after interactive activity (not a fresh empty login).

| Desktop measurement | Observation |
|---|---:|
| Compositor / shell / combined PSS | 131,508 / 10,183 / **141,691 KiB** |
| Idle CPU, compositor / shell | 0.05% / 0.01% of one core over 125 s |
| Idle submissions | 2 (panels update at minute boundaries) |
| Mixed desktop build-through-submit, 100 frames | median 7.950 ms; p95 27.487 ms |
| Compositor process start → both panels and background pixels | 0.305 s |
| Compositor SIGINT → exit | 0.016 s |
| Instrumented live Wayland clients / surfaces at idle | 3 / 6 |

The frame sample includes layer changes, app movement, launcher interaction and host resize. It is **not** a presentation-latency distribution or a guarantee of 60 FPS. Startup includes shell launch, client discovery and framebuffer sampling; it excludes compilation. Shutdown measures the compositor, not a complete logout. The screenshot artifact contains the real Xvfb root at the launcher and after hotplug/transfer, not a reference design.

### Compare the same bare-compositor workload

| Previous workspace suite | [0.0.4 baseline](https://github.com/Hemansh2633B/Auorora/actions/runs/48772146296) | 0.1 alpha on the run above |
|---|---:|---:|
| Empty nine workspaces, compositor PSS | 100,946 KiB | 101,621 KiB |
| Ten mapped clients, compositor PSS | 117,107 KiB | 120,026 KiB |
| Submit median with 1 / 5 / 10 tiles (6 frames each) | 4.207 / 4.364 / 4.643 ms | 4.943 / 4.837 / 5.077 ms |
| Twelve switches, CPU / configures per second | 14.6% / 8.4 | 14.6% / 8.4 |

The reproduced baseline at `04f9d71` ran on an AMD EPYC 9V74, four vCPUs, 16,367,500 KiB RAM, same kernel and software renderer. These are comparable workloads on **different hosted CPUs**, not a controlled speed comparison. The new desktop sample adds panels, two backgrounds, a second output and a second process; do not interpret the difference from the ten-window run as the cost of the shell alone. Run the commands in [session startup](SESSION_STARTUP.md) to collect new numbers. No physical hardware or 30-minute run is reported here.

## 1. Purpose

Aurora aims to be lightweight, but Rust alone does not guarantee low memory use, low power consumption, or smooth rendering. Every performance statement must be measured on a documented system.

Section 2 reports runtime measurements. The budgets in later sections are engineering targets, not measurements or guarantees.

## 2. Workspace workload (0.0.4, 2026-12-11)

[Measured run](https://github.com/Hemansh2633B/Auorora/actions/runs/48769902489), source `d89124f`. Ubuntu 24.04 debug build, 1280×800 scale-one Xvfb host, Mesa llvmpipe (LLVM 20.1.2, 256 bits), 60 Hz submit cap. Runner: Intel Xeon 6975P-C, four available vCPUs, 16,078,396 KiB RAM, kernel `7.0.0-1018-aws`. The compositor, clients and Xvfb run as separate processes; **only compositor costs** are reported below.

| Condition | Observation |
|---|---:|
| Nine empty workspaces | 101,160 KiB PSS |
| Ten mapped SHM windows in master-stack | 117,241 KiB PSS |
| Idle, one second with no changes | 0.0% sampled CPU |
| Twelve workspace switches | 13.2% CPU; 8.3 aggregate toplevel configures/s over 1.44 s |
| Nine layout changes across ten clients | 36.4% CPU; 79.8 aggregate toplevel configures/s over 1.13 s |
| Frame build through submit, 1 / 5 / 10 tiled windows | median 4.722 / 4.343 / 4.542 ms (6 frames per condition) |

Reproduce with `PYTHON=/usr/bin/python3 scripts/test-nested-compositor.sh` and look for `workspace metrics`. The driver reads `Pss:` from `/proc/PID/smaps_rollup` after quiescence. CPU is the delta in user+system process ticks divided by elapsed monotonic time, with 100% equal to one core. A reading of 0.0% over one second means no measurable CPU ticks in that sample, not a promise of zero idle power. Each frame sample asks **one** client to repaint at its current dimensions six times, 70 ms apart, while the other windows remain mapped. The timer includes scene build, GLES drawing, submit and callback queuing, not presentation latency.

Switches alternate between empty and ten-window workspaces. Layout changes cycle master-stack → monocle → floating. The driver sends one chord, waits 75 ms, then sends the next, with 150 ms to settle at the end of each series. Configure rates count events across **all ten** client logs (including activation), not per-client redraw rates. Small, noisy debug-build samples on a shared software renderer are not a monotonic scaling benchmark, soak test or measurement of a complete desktop session.

### Historical nested 0.0.3 observation (2026-12-11)

[PR run 48766855058](https://github.com/Hemansh2633B/Auorora/actions/runs/48766855058), source `6cc3672`, Ubuntu 24.04, kernel `7.0.0-1020-azure`, AMD EPYC 9V74, four available vCPUs, 16,371,780 KiB guest RAM. Debug build, Mesa llvmpipe (LLVM 20.1.2, 256 bits), Winit on one 1280×800×24 Xvfb screen, 60 Hz frame cap. No physical GPU, shell panel or desktop services. The table reports round one of two successful rounds. These are short samples of the CI scenario, **not** the five-minute release benchmark proposed below.

| Sample | Observed value |
|---|---:|
| Idle PSS, first launch / restart | 106,579 / 100,474 KiB |
| Probe + `weston-image` / probe + `weston-simple-shm` | 113,990 / 114,219 KiB PSS |
| Probe with two nested popups on restart | 105,486 KiB PSS |
| Super move / resize | 9.6% / 16.8% CPU; 0.0 / 26.5 toplevel configures/s |
| Client-requested move / resize | 8.6% / 18.4% CPU; 0.0 / 27.0 toplevel configures/s |
| Frame build through submit, application scenario (32 frames) | median 2.798 ms; p95 26.295 ms |
| Frame build through submit, interaction scenario (170 frames) | median 1.198 ms; p95 4.049 ms |

Method: the [nested test](COMPOSITOR_TESTING.md) reads the compositor's `Pss:` from `/proc/PID/smaps_rollup` (not the sum of client memory or Xvfb). It waits 350 ms for startup and observes another 250 ms of quiescence before sampling idle PSS. The two-window samples use the same compositor; the popup sample uses the restarted one. CPU is the change in process user + system ticks from `/proc/PID/stat`, divided by elapsed monotonic time; 100% represents one core. Each drag has 20 synthetic motion steps about 35 ms apart, one measurement per operation over 0.82–0.83 s. Configure rate counts the test client's `xdg_toplevel.configure` events over the same interval. Moving requires no global-position configure. These rates do **not** measure input saturation.

The debug `render_us` timer covers building the scene, GLES drawing/submission and queuing frame callbacks on the compositor thread. Aggregates include startup frames. They do not measure vsync, photon latency or the time the GPU took to present a buffer. Samples vary between CI hosts; the maximum/p95 is not a latency guarantee. The job prints fresh measurements and the runner description on each execution.

### Historical 0.0.1 baseline

No Aurora process could be built or started in the available sandbox; therefore PSS, RSS, idle CPU, startup time, output renderer at runtime, and connected client count are **not measured**. No value is inferred from the project's target bands below.

Available environment context: Linux x86_64 kernel `6.1.158`; 2 visible Intel Xeon virtual CPUs reported at 2.60 GHz; approximately 3.85 GiB RAM; no `DISPLAY`, `WAYLAND_DISPLAY`, or `XDG_SESSION_TYPE`; and no GPU/driver model available. `rustc`, `cargo`, and `pkg-config` are absent. As a result, process-level `smaps_rollup` and idle CPU collection do not apply. The intended source backend is Winit + GLES/EGL; the actual renderer/GPU remains unknown until runtime validation. See [Implementation status](IMPLEMENTATION_STATUS.md).

## 3. Reference benchmark conditions

Every published result must state:

- CPU model and core count.
- Installed RAM.
- GPU model and driver/Mesa version.
- Kernel and distribution version.
- Rust build profile and commit hash.
- Display resolution and refresh rate.
- Number of active outputs.
- Compositor backend.
- Number and type of open application windows.
- Session services enabled.
- Measurement tool and exact command.
- Warm-up period, measurement duration, and repetitions.

Initial baseline condition:

- One 1920×1080, 60 Hz output.
- One workspace.
- Aurora compositor, shell, and required idle services running.
- No third-party application windows.
- No animation or wallpaper slideshow active.
- Session idle for five minutes after startup.

Add separate test profiles for multi-monitor, HiDPI, high refresh rate, and application load.

## 3. Proposed idle memory budget

Target: **at most 220 MiB combined PSS** for the persistent Aurora user-session processes in the baseline condition.

| Process group | Initial PSS budget |
|---|---:|
| Compositor | 40–90 MiB |
| Shell | 25–50 MiB |
| Essential service processes | 20–50 MiB |
| Session and ancillary processes | 10–30 MiB |
| **Combined target** | **95–220 MiB** |

These bands are planning allocations, not measured facts. If the total exceeds the target, report the actual breakdown before changing the target.

Do not count closed applications as part of idle persistent-process memory. Also report system-wide session memory separately.

### Important accounting distinctions

- **RSS:** pages resident in a process; summing RSS can double-count shared pages.
- **PSS:** shared pages apportioned across processes; useful for comparing process groups.
- **USS:** private resident memory; useful for identifying process-specific footprint.
- **cgroup memory.current:** cgroup-level memory accounting; may include categories not represented by summed process PSS.
- **GPU memory and scanout buffers:** report separately when the platform exposes them. Do not assume process PSS fully accounts for VRAM or all driver allocations.

Publish the metric name and scope. Never label a sum of process RSS as total desktop memory.

## 5. Proposed responsiveness targets

| Metric | Initial target | Measurement note |
|---|---:|---|
| Idle CPU | <1% average | Five-minute idle window; specify CPU accounting method |
| Panel interaction | <50 ms median; <100 ms p95 | Input event to visible response |
| Launcher ready | <150 ms p95 | Trigger to interactive search surface |
| Keyboard input handling | <20 ms p95 | Compositor dispatch path, excluding application work |
| 60 Hz frame budget | 16.67 ms | Avoid missed presentation deadlines |
| Compositor CPU frame work | <8 ms p95 | A target for compositor-side work, not full display latency |
| Login to usable shell | <5 s | From session start to panel and launcher readiness |
| Sustained memory growth | No unexplained upward trend | Long-running soak test |

These targets need refinement after a real prototype exists. Measure latency distributions rather than reporting only a best-case number.

## 5. CPU and power principles

- Prefer event-driven updates over polling.
- Do not continuously repaint static surfaces.
- Stop or reduce animations when surfaces are occluded or the session is idle.
- Schedule frames only when content changes or a frame is required.
- Avoid unnecessary background worker threads.
- Cache decoded icons and immutable resources within bounded limits.
- Avoid repeated large allocations during pointer movement and window resize.
- Debounce settings writes and use atomic updates.
- Use system service signals instead of periodic polling where possible.
- Verify that high refresh-rate outputs do not cause excessive idle wakeups.

## 6. Rendering and frame pacing

For each supported output mode:

- Measure compositor CPU time per frame.
- Measure missed or delayed presentation deadlines.
- Measure frame pacing under window movement, resize, fullscreen video, and multi-window load.
- Record renderer/backend and direct-scanout behavior.
- Test both software/shared-memory clients and accelerated clients.
- Test suspend/resume and output hotplug.

A 60 FPS average alone is insufficient. Record percentile frame times and visible stutter.

## 7. Benchmark tools

| Tool | Use |
|---|---|
| `/proc/<pid>/smaps_rollup` | Process PSS, RSS, and private/shared memory |
| `systemd-cgtop` | Service and cgroup resource observation |
| `perf` | CPU profiling and scheduling analysis |
| `heaptrack` | Heap allocation profiling |
| `cargo-flamegraph` | CPU flame graphs |
| `journalctl` | Startup and service logs |
| `wayland-info` | Client-visible Wayland globals and output information |
| `sysprof` | System-level profiling where available |

Tool availability and exact commands vary by distribution.

## 8. Test scenarios

1. Idle session for five minutes after warm-up.
2. Open and close ten ordinary Wayland windows.
3. Move and resize windows continuously for one minute.
4. Switch workspaces repeatedly.
5. Open launcher, search, and dismiss repeatedly.
6. Play video in a client window.
7. Connect and disconnect a display.
8. Suspend and resume.
9. Run a 30-minute session soak test.
10. Restart shell and individual services while applications remain open.

## 9. Regression policy

- Keep a baseline report for each reference machine.
- Compare the same scenario and tool version.
- Investigate sustained PSS growth, new background wakeups, or frame-time regressions.
- Avoid blocking all changes on noisy microbenchmarks; require repeatable evidence.
- Publish before/after numbers when a performance claim is made.
- Never tune away correctness, accessibility, or security to meet a memory target.

## 10. Release performance report

Each preview release should include:

- Hardware and software test environment.
- Compositor and shell PSS separately.
- Total Aurora process-group PSS.
- cgroup memory accounting, if available.
- GPU memory observation, if available.
- Idle CPU and wakeup behavior.
- Startup timing.
- Frame-time percentiles.
- Test repetitions and known measurement limitations.

## 0.3 isolated desktop soak (development evidence)

[Run 48810021764](https://github.com/Hemansh2633B/Auorora/actions/runs/48810021764), `454fea8`: private Ubuntu/Xvfb software-rendered session, synthetic profile, no physical peripherals or real system services. 128 synchronous Notify requests: median 2.57 ms, p95 10.81 ms (not time-to-photon). After a 125-second idle interval: compositor 104141 KiB PSS / 0.04% CPU; shell 6029 KiB, notifications 22961 KiB, Settings 31255 KiB, file backend 15835 KiB, history 202664 KiB, config daemon 12480 KiB, all 0.00% CPU at displayed precision. These are process samples, not total machine memory. The GTK4 history window was open under software rendering; do not start it on every copy. Scheduler wakeups were unavailable rather than estimated. Not a release-head measurement or a physical desktop benchmark. Repeat with `scripts/soak-desktop-integration.sh` (3 min) or `AURORA_SOAK_SECONDS=1800 scripts/soak-desktop-integration.sh`.

[Run 48811998366](https://github.com/Hemansh2633B/Auorora/actions/runs/48811998366), `946bf28`: same 125-second soak, GTK4 history now using the Cairo renderer. PSS in KiB: compositor 124414, shell 6488, notifications 23771, Settings 32177, file backend 17040, history 28125, config daemon 12232. Compositor/shell averaged 0.04%/0.01% CPU; other sampled processes rounded to 0.00%. Notify median/p95 2.70/13.96 ms. Scheduler wakeups unavailable. The **separate** two-output nested test in this run measured 0.316 s from launch to panel pixels and render-submit median/p95 18.989/32.030 ms (113 samples) on llvmpipe, 4 vCPUs, AMD EPYC 9V74. The lower history PSS is one observation on a different runner, not a hardware-independent saving.

## 0.3.1 five-minute software-rendered sample

[`e08d788`, Rust CI job 150121794946](https://github.com/Hemansh2633B/Auorora/actions/runs/48824463672/job/150121794946): Ubuntu 24.04 Xvfb, llvmpipe LLVM 20.1.2, kernel 7.0.0-1020-azure, AMD EPYC 9V45, four vCPUs. After 128 synchronous Notify requests (median **2.12 ms**, p95 **12.44 ms**) the integrated fixture idled 300.0 s:

| Process | Final PSS (KiB) | CPU (% of one core) |
|---|---:|---:|
| Compositor | 124762 | 0.04 |
| Shell | 6374 | 0.00 |
| Notifications | 23713 | 0.00 |
| Settings | 32675 | 0.00 |
| Portal backend | 16889 | 0.00 |
| History | 28311 | 0.00 |
| Config service | 12222 | 0.00 |

Sum **244946 KiB (239.2 MiB)**, not total machine/session memory. Wakeups unavailable. This does not demonstrate the 220 MiB ambition. Separate two-output test: startup to observed pixels 273 ms, 3 clients/6 surfaces, two frames in 125 s idle, render submit median 7330.5 µs/p95 24689 µs (106 samples), SIGINT to exit 32 ms. Not native scanout or end-to-end input latency. One Qt launch/close series ended at 109863, 112263, 114663 KiB compositor PSS; three observations cannot distinguish allocator retention from leakage. Reproduce before inferring a trend.

`tests/apps/report.py` summarizes the raw session artifact (`summary.json`): median and nearest-rank p95 observed frame/usable latency, startup PSS and FDs by app, readable session PSS and per-app CPU-tick deltas by phase. CPU is percent of one logical CPU. The six starts include the initial interactive run, four consecutive warm starts and a final reopen with other apps resident; raw ordering is preserved. Copy interaction includes issuing Paste and waiting for the directory view, not just the copy syscall. PTY burst measures producer completion, not the last painted character. Debug build under Xvfb/software rendering; do not extrapolate to installed startup, hardware graphics or battery life.

### Candidate `eb63866`: interactive nested run

[Passing short job](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/job/152718180247) · [raw measurements and full frames](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/artifacts/16904554529) · [summary JSON](evidence/0.4/short-eb63866.json). Ubuntu 24.04 hosted runner, Winit on a private 1280×800 Xvfb, software rendering, GTK Cairo; six launches per app. Profile and test fixtures were local and disposable. p95 is nearest-rank (therefore the maximum of six), not a population-level latency estimate.

| App | First observed frame ms, median / p95 | First usable control ms, median / p95 | Startup PSS KiB, median / p95 | FDs median / p95 |
|---|---:|---:|---:|---:|
| Files | 95.70 / 239.62 | 141.51 / 282.43 | 24,571.5 / 24,607 | 15 / 15 |
| Terminal | 97.92 / 183.74 | 112.35 / 252.18 | 23,727 / 23,759 | 13 / 13 |
| System Monitor | 93.25 / 98.36 | 95.67 / 291.57 | 22,935.5 / 23,012 | 11 / 11 |

Files copied 13,631,488 bytes, verified byte-for-byte, in **69.71 ms** from Paste to observing the new destination entry (about 186.5 MiB/s for this cached local case). Terminal's 15,000-line producer completed in **133.47 ms** including input dispatch. After reopening all three apps the measured session tree used **232,821 KiB PSS** (one snapshot; no unreadable entries reported). This short run is not idle CPU or leak evidence. Neither new application startup nor copy throughput has a matching 0.3 application baseline.

The [paired service comparison](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807642/job/152718180143) on the same candidate separately built and exercised the 0.3.2 reference on the same runner ([raw JSON](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807642/artifacts/16907861707)). Sampled eight-process PSS: **221,112 → 199,885 KiB**; CPU: **0.043 → 0.050%** of one core. First frame: 196.160 → 196.218 ms; control readiness: 100.868 → 100.906 ms. Notify median/p95: 0.375/3.716 → 0.428/3.276 ms; Settings1.Read median/p95: 0.468/0.753 → 0.569/1.347 ms. This sample used less memory but had worse Read latency; it is not evidence of a general speedup. It compares the matched service fixture, **not** the new applications or installed RPMs.

### 30-minute application soak (`eb63866`)

[Passing job](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/job/152718181261) · [raw samples and captures](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/artifacts/16909705304) · [phase distributions](evidence/0.4/soak-eb63866.json). Five minutes idle, five minutes cycling the picker/PTY bursts/file refresh/process churn/workspaces, then twenty minutes with sampling and the apps still open. Sampling target 5 s; work takes additional time during activity. Reopened tree PSS 231,676 KiB. No unreadable process was reported within the measured tree.

| Phase | Samples | Readable session PSS KiB median / p95 | Files CPU % median / p95 | Terminal CPU % median / p95 | Monitor CPU % median / p95 |
|---|---:|---:|---:|---:|---:|
| Idle | 60 | 232,715 / 233,219 | 0 / 0 | 0 / 0 | 0.80 / 1.20 |
| Activity | 48 | 235,487 / 236,057 | 1.72 / 10.11 | 0.65 / 0.98 | 4.24 / 9.93 |
| Post-activity | 240 | 237,141 / 237,625 | 0 / 0 | 0 / 0 | **7.37 / 10.77** |

Post-activity per-app PSS median/p95 KiB: Files 20,479/20,479, Terminal 20,249/20,249, Monitor 19,337/19,817. File descriptor median/p95: Files 15/15 throughout; Terminal 13/13 idle, 14/15 active, 15/15 post-activity; Monitor 11/11 throughout. The fixture completed orderly teardown. This does **not** prove zero growth: the tree retained about 4.3 MiB more median PSS post-activity than initially idle. Monitor CPU was substantially higher after activity. Focus/visibility and workload history are not matched across these two phases; profile the visible monitor before making a power or efficiency claim. `0.00%` means no tick delta at the reporting resolution, not zero instructions executed.

## 0.5 development

The 0.5 Monitor changes avoid tokenizing every proc stat into a vector, unnecessary case folding for empty searches, and formatting/GTK label lookups for unchanged visible rows. Sampling still awaits one worker, with the configured interval, a 120-point chart, 256 displayed rows and PID/start-time identity. This removes work by inspection; it does **not** by itself explain or quantify the historical post-activity rise. Compare identical software-rendered workloads, sampler intervals, focus/visibility and process counts.

Isolated parser comparison on the agent CPU, `rustc 1.88.0 -O`, same synthetic 50-field row, 25 alternating paired batches × 100,000 calls: 0.4 baseline median/p95 **565/608 ns** versus candidate **282/295 ns** per parse. [Machine-readable result](evidence/0.5/stat-parser.json); reproduce with `python3 scripts/bench-monitor-stat.py abde154 4fd0866`. This excludes `/proc` I/O, GTK and rendering. Do not extrapolate this ratio to desktop CPU. A separate 1800-second GTK soak uses 5 minutes idle, 10 minutes of activity and 15 minutes of post-activity observation; the legacy 5/5/20 workload remains for matched comparisons.

**Reproduction on the requested base:** the [abde154 1800 s run](https://github.com/Hemansh2633B/Auorora/actions/runs/49619841852/job/152811809791) completed the original workload. Monitor CPU median/p95 (% of one core) was **1.00/1.20** initial idle (59 intervals), **4.95/7.55** activity (48), **1.00/1.40** post-activity (237). [Summary](evidence/0.5/monitor-baseline-abde154.json). It did **not** reproduce sustained 7.37% post-activity CPU on this runner. Do not attribute the older observation to unbounded history or claim to have fixed a reproducible busy loop. Keep the matched workload and separate main-thread counters for future regressions.

For a traced physical session `report.json` summarizes up to the first 4,096 observed samples of render-and-submit duration, monotonic kernel inter-flip interval and preview request-to-presentation duration (microseconds, count/median/nearest-rank p95). A count of zero means **not observed**, not zero latency. Inter-flip intervals include idle gaps. In nested tests `shell-metrics.json` measures the observer's time to accessible controls and records shell PSS/FDs before and after output reconnect and restart; scheduling and AT-SPI traversal contribute to these numbers. `components.json` groups phase samples by process instance and excludes intervals across PID reuse. Bus-activated services outside the observed process tree are not counted as zero-cost.

[Short GTK observation, c6a4194](https://github.com/Hemansh2633B/Auorora/actions/runs/49627811403/job/152840365508): process start → observed panel **208 ms**, launcher shortcut → focused search **140 ms**, Alt+Tab → accessible task **87 ms**, shell termination → two replacement panels **517 ms**. Shell PSS/FDs were 76,135 KiB/15 initially, 79,172/16 after reconnect and 74,883/15 after process restart. [Single observation](evidence/0.5/shell-c6a4194.json), not a phase distribution or a leak test.

The short source GTK review has a separate `desktop-census.json` fixture, outside the matched 1800 s phase timer. With Terminal, Files, Monitor, Settings and Clipboard open it measures the same required process instances before and after virtual output removal/recreation; after shell restart only the shell may be replaced. Known notification and portal bus owners are looked up without activation; optional XWayland is counted only if running. Each observation pairs tick counts over a measured two-second window and records PSS/FDs per process. The named PSS subtotal is not whole-system memory; missing roles are explicit.

### Matched candidate and longer GTK workload

Both d498cf4 1800 s jobs completed. CPU below is percent of one core, median / p95. These are per-run distributions, **not confidence intervals**. The first two rows ran the original 5 min idle / 5 min activity / 20 min post workload with the fallback shell; the GTK row has 10 minutes of activity and 15 minutes post and is **not** the same treatment.

| Shell and revision | Monitor idle | Monitor activity | Monitor post | Readable session PSS KiB, post median / p95 |
|---|---:|---:|---:|---:|
| SCTK abde154 | 1.00 / 1.20 | 4.95 / 7.55 | 1.00 / 1.40 | 262,080 / 262,116 |
| SCTK d498cf4 | 0.60 / 1.00 | 3.29 / 6.83 | 0.60 / 1.00 | 262,637 / 262,637 |
| GTK d498cf4 | 0.80 / 1.00 | 4.81 / 12.03 | **7.27 / 11.93** | 349,175 / 349,219 |

[Matched candidate measurements](evidence/0.5/matched-soak-d498cf4.json) · [raw artifact](https://github.com/Hemansh2633B/Auorora/actions/runs/49626273021/artifacts/16924292012) · [GTK measurements](evidence/0.5/gtk-soak-d498cf4.json) · [raw artifact](https://github.com/Hemansh2633B/Auorora/actions/runs/49626273021/artifacts/16923142323). Monitor FDs median/p95 stayed 11/11 throughout both candidate runs. Matched post median PSS for Monitor increased from 19,329 to 19,631 KiB. In the GTK workload the session retained 55,485 KiB more median readable PSS post than idle; attribution requires component measurements. The high post-activity CPU **does recur** under the longer GTK exercise, despite the faster parser. Focus at activity end varies with the last iteration; these samples alone do not establish the cause. Do not claim the desktop idle CPU problem is fixed.

### What was left in front?

The soak changes the selected task once per activity iteration, in the order Terminal → Files → Monitor. A time limit, not a fixed iteration count, ends activity. One phase sample is recorded per completed iteration. Same phase duration therefore **does not imply the same final foreground task**. Here is the last *requested* task reconstructed from each activity count; this is not an independent observation of focus.

| Revision / workload | Completed activity iterations | Last task requested | Post Monitor CPU % median / p95 |
|---|---:|---|---:|
| eb63866 / 5 min activity | 48 | Monitor | 7.37 / 10.77 |
| abde154 / 5 min | 49 | Terminal | 1.00 / 1.40 |
| d498cf4 / 5 min | 49 | Terminal | 0.60 / 1.00 |
| d498cf4 / 10 min GTK | 96 | Monitor | 7.27 / 11.93 |
| [9105d16 / 5 min](evidence/0.5/matched-soak-9105d16.json) | 49 | Terminal | 1.00 / 1.20 |
| [9105d16 / 10 min GTK](evidence/0.5/gtk-soak-9105d16.json) | 98 | Files | 0.60 / 1.00 |

In the [short controlled test at 51d131f](https://github.com/Hemansh2633B/Auorora/actions/runs/49633968883/job/152862440391), the same Monitor PID used median **4.75%** while active (main thread **4.50%**), **0.00%** paused and **0.75%** sampling on another workspace. Four two-second intervals per condition; paused p95 was 8.50%, so this is not a steady-state or power claim. The data support visible UI work as a contributor; they don't apportion it between drawing, layout, AT-SPI and row updates. Later reports include iteration count, last requested task and a passive AT-SPI snapshot of active suite windows at the start of the post phase. Missing observation is not proof that nothing was focused.

[178ee3c GTK 30-minute run](https://github.com/Hemansh2633B/Auorora/actions/runs/49634175864/artifacts/16928902604): 98 activity iterations ending with a Files request, post Monitor CPU **0.60/1.00%**, main thread **0.60/0.80%** (178 intervals). [Matched SCTK run](https://github.com/Hemansh2633B/Auorora/actions/runs/49634175864/artifacts/16930510499): 49 iterations ending with Terminal, same post medians/p95 (239 intervals). Neither is a foreground-Monitor-to-foreground-Monitor comparison. The short harness now records opt-in `CLOCK_THREAD_CPUTIME_ID` deltas for enumeration, worker sort, chart draw and GTK table update; its JSON contains only stage, monotonic end time and thread CPU nanoseconds. The scopes exclude GTK layout, painting outside the chart and accessibility delivery. The two long workloads do not enable stage tracing.

At `aa377ad` the passive AT-SPI phase-boundary observation succeeded: [GTK raw artifact](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276693/artifacts/16933430492) observed **Files active** after 98 iterations; Monitor post CPU was **0.60/1.00%** (178 intervals), main thread 0.60/0.80%, readable session PSS 352,832/352,844 KiB. The [matched fallback artifact](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276693/artifacts/16933215655) observed **Terminal active** after 49; Monitor post CPU was **0.80/1.00%** (238 intervals), main thread 0.60/0.80%, session PSS 261,429/261,449 KiB. This verifies what was active **in these runs only**; neither measured sustained visible Monitor CPU.

## 0.8 comparison rules

Run `applications.yml` on the exact candidate: short launch/interaction, GTK 1800s (600s activity), matched SCTK 1800s (300s activity). Compare **within** one shell/workload to its final 0.5 counterpart, including observed foreground app, refresh interval, visibility, sampling pause and renderer. Report median/p95 with interval count; missing PSS/FD readings are not zero. Short visibility controls and long normal-rate phases have different instrumentation. For the native harness analyze PSS, FD count and CPU of the measured processes, render/submit and kernel completion intervals separately; `queued KMS frame` now counts a **card submission**, not one per enabled head. Do not pool idle gaps or different refresh rates to infer device throughput. No power, vendor or physical efficiency result follows from the nested suite.

## 0.11 comparison protocol

The paired service workload now builds merged 0.10 (`6811d7bc`) and the proposed 0.11 checkout. The comparison verifies both revision fields before reporting observations; the workload, idle duration and resource measurements are unchanged. This is not a physical energy measurement.

## Historical 0.10 comparison protocol

`AURORA_COMPARE_DIR=/tmp/aurora-paired scripts/compare-services.sh` at the 0.10 revision ran the full merged 0.9 desktop and its candidate serially with one toolchain, 1280×800 Xvfb, software GL, identical first-frame pixel oracle and 300 s idle. The old migration reference remains separately runnable. Compare per-process PSS and CPU, provider restart latency, 128 notification calls and 100 profile reads; the clipboard batch ends after the receiver checks contents. **Do not compare the historical Python editor to Rust as if it measured a 0.9→0.10 change.**

The application workflow retains raw timestamps, startup samples, actual interaction markers, process/FD counts, readable PSS and `run-environment.json` (SHA, kernel, distro, GTK/VTE/EGL versions, host GL probe, workload and exit status). Sample sleeps are 5 s **plus work**, not fixed 5 s intervals. The long jobs are 30 min total, not 30 min of uninterrupted foreground activity. Source and installed jobs are distinct. For example, merged 0.9's [short GTK review](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142/job/153230352414) observed panel pixels at 426.62 ms after process start and two panels 533.50 ms after restart. These are single software-rendered observations, not a candidate improvement, physical presentation latency or an energy measurement.
