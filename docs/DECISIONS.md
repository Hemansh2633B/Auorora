# Aurora Architecture Decision Records

This file records current decisions and decisions that remain provisional. A decision may be changed when new evidence is available; update the record rather than silently changing the architecture.

## ADR-0001 — Build a complete desktop environment

**Status:** Accepted

**Decision:** Aurora targets a complete desktop environment, not only a panel or a window manager.

**Consequences:** The project needs a compositor, shell, session integration, settings, system services, and native utilities. Components should be developed incrementally.

## ADR-0002 — Wayland-first display architecture

**Status:** Accepted

**Decision:** Wayland is the native display architecture. An X11 desktop session is not a project goal.

**Consequences:** Implement core Wayland protocols first. XWayland may be considered later as an optional compatibility mechanism for legacy applications; it does not change the native-session decision.

## ADR-0003 — Smithay as compositor foundation

**Status:** Accepted, subject to API validation

**Decision:** Use Smithay as the low-level Rust building-block library for the compositor.

**Rationale:** Smithay provides compositor-oriented protocol and backend abstractions without forcing a particular window-management policy.

**Consequences:** Aurora still owns window management, scene policy, rendering choices, and the user experience. Keep upstream Smithay unmodified unless a documented blocker requires otherwise.

## ADR-0004 — Separate shell from compositor

**Status:** Accepted

**Decision:** Run the shell as one or more separate Wayland client processes.

**Rationale:** Shell failure should not terminate ordinary application windows or the compositor.

**Consequences:** Use a documented narrow IPC surface for shell/compositor coordination. The shell must be able to reconnect and reconstruct its state after restart.

## ADR-0005 — calloop in the compositor

**Status:** Accepted

**Decision:** Use the event-loop model supported by Smithay/calloop in the compositor. Do not introduce Tokio into the compositor by default.

**Rationale:** The compositor has a latency-sensitive event and frame lifecycle. A second async runtime would add complexity without a demonstrated benefit.

**Consequences:** Independent services may use Tokio where useful.

## ADR-0006 — Iced as leading application GUI candidate

**Status:** Provisional

**Decision:** Evaluate Iced for conventional native application windows such as Settings and System Monitor.

**Rationale:** Iced offers a Rust-native application UI model and renderer choices.

**Open validation:** Accessibility, text input, HiDPI, native Wayland behavior, startup and memory footprint, and maintenance fit.

**Important limitation:** Do not assume the stock Iced window shell provides layer-shell surfaces. The desktop shell must first prototype direct Wayland/SCTK integration.

## ADR-0007 — Reuse Linux system services

**Status:** Accepted

**Decision:** Integrate with PipeWire, NetworkManager, BlueZ, polkit, logind, and the xdg-desktop-portal ecosystem rather than reimplementing them.

**Consequences:** The desktop must handle services being absent, inactive, or permission-restricted. Distribution packaging must document runtime dependencies.

## ADR-0008 — Performance claims require reproducible measurements

**Status:** Accepted

**Decision:** Treat memory and latency numbers as targets until measured on documented reference hardware.

**Consequences:** Report PSS, RSS, cgroup memory, and GPU allocations distinctly. Never publish aspirational numbers as measured results.

## ADR-0009 — GPL-3.0 repository license remains in place

**Status:** Accepted

**Decision:** Preserve the existing LICENSE file and require compatible contributions.

**Consequences:** Review dependency and asset licenses. Any future licensing change must be an explicit maintainer decision.
