# 0.5.0 qualification ledger — draft, not a release sign-off

**Historical baseline.** These results and design notes refer to the revisions discussed below. For current behavior and test evidence see [architecture](ARCHITECTURE.md) and [0.9 qualification](QUALIFICATION_0.9.md).

A result belongs to the revision and environment listed, not to every later commit in PR #12. `NOT RUN` includes checks for which no completed candidate evidence is available. All hardware rows require a report naming the booted revision, driver and actual scenario.

| Boundary / scenario | Revision | Result | Evidence or limit |
|---|---|---|---|
| Source build, native policy/unit tests and desktop services | aa377ad | PASS | [Native](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276701), [services](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276807) |
| Source nested preview, short app/AT-SPI and captured frames | aa377ad | PASS | [0s fixture](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276693/job/152899282852); Xvfb, not KMS |
| Two-head Winit transaction / rollback | 9105d16 | PASS | [Nested editor](https://github.com/Hemansh2633B/Auorora/actions/runs/49632387133/job/152856722900); one host canvas |
| Matched SCTK and GTK 1800 s application runs | 178ee3c | PASS | [Measurements](PERFORMANCE.md); not an efficiency sign-off |
| Fedora 44 RPM build and 0.4 upgrade/removal | aa377ad | PASS | [Package transaction](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276656) |
| Installed GTK panels, historical Xvfb observer | aa377ad | FAIL | [Exact artifact rerun](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276656/job/152921532539); stops before keyboard test |
| Same RPM, host-sized capture on 1280×800 Xvfb | aa377ad | PASS (pixels only) | [Replay](https://github.com/Hemansh2633B/Auorora/actions/runs/49651176021/job/152924095386), both 640×36 probes had 214 distinct colors; not an installed-suite pass |
| Same RPM, installed Super+F10 → panel ownership | aa377ad | FAIL | Same replay, host focused, GTK peer active, `panel_keyboard=0` even after calibrating the X server keymap |
| Output-specific AT-SPI names, active GTK widget + compositor focus, one/two-head captures, three app windows after shell restart | dab9af1 | PASS (source GTK contract only) | [Short job](https://github.com/Hemansh2633B/Auorora/actions/runs/49650807103/job/152922756949) subsequently **failed** its independent census: relaunched Monitor forwarded to the existing bus owner. Do not count the whole job as green. |
| Hardware-independent KMS failure policy | aa377ad | PASS (policy only) | No simulated ioctl is counted as driver acceptance |
| Manual Orca announcements / keyboard usability | all | NOT RUN | [Operator worksheet](SHELL_ACCESSIBILITY_TESTING.md) |
| Physical GPU allocation, scanout, driver rejection and rollback | all | NOT RUN | No seat/device available |
| Physical monitor hotplug, mixed DPI, VT and input-device turnover | all | NOT RUN | No physical output or input fixture |
| Physical suspend/resume and fresh presentation after wake | all | NOT RUN | A simulated pause is not sleep |

Native device-wide multi-head transactions are **unsupported**, not a passing simulation. Keep the staged login entry disabled, SCTK independently testable and PR #12 draft until the final RPM passes the full installed GTK gate. See [KMS design](KMS_CARD_OWNER_DESIGN.md).

### Isolating the two installed failures

[Four-way controlled replay](https://github.com/Hemansh2633B/Auorora/actions/runs/49651787462/job/152926293624), Fedora RPM artifact `16929811214` (aa377ad), separate private sessions. The default Xvfb root was **640×480**; the Winit client was **1280×800**, origin (0,0). The entire second panel starting at x=640 was *outside the observable framebuffer*. Cropping the root image silently padded it with black. Neither a GTK mapping log nor a longer timeout can fix that observer. With a 1280×800 root, both expected rectangles had 214 distinct sampled colors. Reapplying the evdev/pc105/us host keymap did not change the result for symbolic `xdotool key --clearmodifiers Super_L+F10` (panel_keyboard=0). On the **same map, renderer and binaries** physical XTEST press/release of level-zero Super_L and F10 changed panel_keyboard to **2**, the active output. This localizes the second failure to host chord injection, not GIO discovery or missing GTK panel buffers. The installed acceptance driver uses that exact physical chord once and still requires the actual focused GTK button, Tab traversal, compositor focus and Escape release. The diagnostic replay by itself does not qualify widget traversal, launches or restart.

At `aa377ad`, [both 1800 s runs](https://github.com/Hemansh2633B/Auorora/actions/runs/49644276693) also passed, with observed foreground app recorded. At `e100b9e`, the [short suite](https://github.com/Hemansh2633B/Auorora/actions/runs/49651806783/job/152926350860) passed with bus-owner census and stage trace. At `bd07660`, [native build and fault tests](https://github.com/Hemansh2633B/Auorora/actions/runs/49652392024/job/152928436789) passed including draining pending flips before CRTC reassignment. Not physical hardware results.

**Full graphical replay: PASS, RPMs built at `dab9af1`, observer at `52f1242`.** [Fedora job](https://github.com/Hemansh2633B/Auorora/actions/runs/49653306654/job/152931737468) · [full-resolution originals and metrics](https://github.com/Hemansh2633B/Auorora/actions/runs/49653306654/artifacts/16933821131) · [inspected top panels](evidence/0.5/fedora-top-dab9af1.jpg). Fallback installed app/portal/service tests and both GTK sessions passed inside the interpreter-denying domain. The two top panels reserved y=0..35; the two HighContrast enlarged bottom panels reserved y=764..799. Observed first panel pixels 304/319 ms (top/bottom); launcher focus 91/91 ms; switcher task 121/120 ms; replacement panel trees 434/526 ms. Each is **one observation**. Files, Terminal and Monitor survived shell restart; Settings1 was usable on new PIDs in 11 ms in each session. The top thumbnail shows distinct Applications and workspace controls on both heads. One bottom thumbnail annotation chunk exceeded the per-step notice count; that incomplete thumbnail was not used. Original PNGs remain in the artifact. Final-head qualification must build and test its own RPMs.
