# Desktop applications (0.4 development)

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

Files, Terminal and System Monitor are independent GTK4/GApplication processes. None is a compositor plugin. `aurora-ui::application` subscribes to the existing Settings1 profile once on primary startup, holds Chrome for the application lifetime and releases the subscription at shutdown. `app_window` supplies a header bar and scalable content box; `action` binds named window actions to accelerators. Controls retain toolkit text scaling, selection and focus styling. A missing configuration service is not an application startup failure.

| Process | Identity | Expensive work | Retained state |
|---|---|---|---|
| `aurora-files` | `org.aurora.Files` | GIO child enumeration in async batches, one local transfer worker per window | 32,768 metadata entries, 128 visible per page, 256 queued transfers, 32 transfer outcomes, 64 bookmarks/history locations |
| `aurora-terminal` | `org.aurora.Terminal` | VTE PTY + child watch; shell discovery on a worker | ≤32 tabs, 10,000 scrollback lines per tab |
| `aurora-system-monitor` | `org.aurora.SystemMonitor` | One worker per sample; next sample starts after completion | 120 chart points, ≤32,768 process identities, top 256 matching rows |

**Decision: use VTE, not a terminal parser.** Lock `vte4` 0.8 and `vte4-sys` against the workspace's gtk4 0.9/GLib 0.20 ABI; link `vte-2.91-gtk4`, not the GTK3 build. Fedora resolves the pkg-config capability at build time. VTE implements PTY resize, decoding, selection, escape processing and reaping. It is confined to the optional Terminal RPM.

**Decision: Linux `/proc` and pidfds.** The monitor uses unprivileged kernel counters rather than invoking `ps` or `kill`. The CPU delta denominator is elapsed monotonic time and USER_HZ for processes; aggregate/core percentages use non-guest tick deltas and treat idle+iowait as idle. PID and start ticks identify a process between samples. Signal delivery uses a pidfd opened *before* revalidation. There is no PID-only fallback, privileged helper or cmdline collection.

**Decision: advertise capabilities rather than sharing mutable WM state.** V1 control datagrams remain supported. The shell negotiates `2 hello` for a `2 state` header plus up to eight output summaries (`output<TAB>count<TAB>title<TAB>app_id`); metadata is stripped of control characters and bounded to 40 characters per field. `2 cycle OUTPUT` applies only for the subscribed peer and an enabled output. Input datagrams over 128 bytes are discarded. `2 info` is read-only and cannot take over the subscription. Focus stays with compositor policy. Same-user access to a private runtime socket is not a sandbox boundary.

While the launcher is open, a V2 snapshot may also include up to 24 `task<TAB>id<TAB>title<TAB>app_id` rows for its output/current workspace. The limit is on rows, not the workspace capacity; direct Alt+Tab still cycles all eligible tasks. Type `@` in the launcher (or click the panel task summary) to search this list. Return sends `2 focus OUTPUT WINDOW`. Only the subscribed peer, matching open launcher, active workspace, live mapped identity and matching output may activate it; a stale id cannot resurrect a window. Closing the picker does not launch an executable. The decoder discards oversized datagrams rather than parsing a truncated row.

### Local launcher queries and workspace actions

Both launchers accept `settings:sound` (Audio), `actions:layout` (cycle the current layout), `=(12 + 3) * 4`, and `=2 GiB to MiB`. Arithmetic and conversions are local, bounded Rust operations: no shell, network, expression interpreter or subprocess. Use decimal numbers and case-sensitive unit symbols. GTK can copy a result on activation. All fourteen section names are also accepted by `aurora-settings SECTION` and its desktop entry. GTK additionally supports `places:downloads` for configured XDG locations, application desktop actions on result rows, and a **Copy emoji…** chooser. Places do not enumerate or index folder contents.

Version 2 state also carries the configured `space` roster. `2 minimize-all` toggles a workspace-owned batch for the subscribed shell. `2 action OUTPUT ID` is only interpreted for the open ordinary launcher on that output and one of the fixed entries in `bindings::DESKTOP_ACTIONS`. Neither protocol is a generic key injection or command execution API.
