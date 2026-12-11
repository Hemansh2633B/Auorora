# Aurora Performance Budgets and Benchmarking

## 1. Purpose

Aurora aims to be lightweight, but Rust alone does not guarantee low memory use, low power consumption, or smooth rendering. Every performance statement must be measured on a documented system.

The values below are **proposed engineering targets**. They are not measurements of the current repository or guarantees for future releases.

## 2. Prototype baseline status (2026-12-11)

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
