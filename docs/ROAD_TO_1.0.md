# What would qualify Aurora 1.0?

The candidate workspace is `1.0.0-rc.1`; these are release gates, not evidence that the gates have passed. See [1.0.1 stable-release preparation](RELEASE_1.0.1.md) for the version-history decision and release-wide checklist.

The [parity programme](PLASMA_PARITY_ROADMAP.md) adds feature gates; it does not waive any hardware, performance, security or accessibility requirement below.

**Candidate decision: HOLD.** `1.0.0-rc.1` prepares the [personal desktop](PERSONALIZATION.md), not a claim of complete Plasma parity. There is no exact-candidate CI, Fedora payload, physical-seat or manual Orca sign-off recorded here. Before tagging, rerun the gates against the final stable-version commit, not just an RC or the previous main.

**No physical platform is qualified for 1.0 today.** The proposed first scope is Fedora 44, local unprivileged login through libseat, one atomic DRM card, GLES composition to linear XRGB8888 primary buffers, and explicitly named tested output/input configurations. Winit in an existing graphical login is a separate target. An Ubuntu Xvfb job is not a substitute for either a Fedora login or an operator's observations. Pin the final SHA, lockfile, RPMs and evidence before deciding support.

| Gate | Required observation on the candidate | Still needed for release |
|---|---|---|
| 1 · Install/remove | Clean base, isolated apps, session, suite, upgrade and removal with no change to default login | Installed-payload and interrupted-transaction recovery results |
| 2 · Nested | First frame, real client input, shell replacement, process and socket teardown | Repeat on the final build |
| 3 · Native scope | Login to a readable first frame and return to another working login | Named hardware reports, driver, kernel and seat provider |
| 4 · Display | Hotplug, preview/Keep/Revert, lost connector, editor death; see the result on each screen | Real scanout and restoration failures on each claimed configuration |
| 5 · VT/sleep | Switch away/back and suspend/wake repeatedly with input and frame recovery | Human observation after every transition |
| 6 · Input | Internal and external keyboards, F-row/firmware, touchpad and reconnect worksheet | Per-device results; no inferred Fn-lock |
| 7 · Apps | Files conflict/cancel/removal, VTE tab/child exit, Monitor identity turnover | Installed workloads including failure paths |
| 8 · Third-party scope | GTK3/4, Qt Wayland, layer-shell, supported X11 subset and chooser clients | Re-run the [compatibility matrix](COMPATIBILITY_MATRIX.md); no universal X11 claim |
| 9 · Portals | Independent concurrent requests, cancellation, timeout, owner loss, document grants/revocation | Public frontend, Rust and reference runs plus installed gate |
| 10 · Settings | Invalid profile, backup restore, stale revisions, owner turnover, data survives upgrade | No pending write replay or replacement-owner success |
| 11 · Accessibility | Focused names/roles, keyboard-only flow, large text and contrast | Manual Orca walkthrough including overview and error paths |
| 12 · Security | Review changed file/clipboard, bus authority, input, runtime endpoints and process supervision | Explicit review of remaining same-user boundaries; no capture |
| 13 · Resources | Matched scenarios: first frame/launch, CPU, PSS, FDs, child count, churn and idle | Review distributions and growth, not one best sample |
| 14 · Reproducible automation | Locked Winit/native tests, Clippy/docs, service, application and Fedora jobs | Green exact-release runs, artifact identities and commands |
| 15 · Documentation | Preview, install/upgrade/remove, config, recovery, architecture and diagnostics match payload | Walk through as user and operator |
| 16 · Exclusions | Publish tested device/application scope, failures and limitations with workarounds | Reviewed scope; no silent waivers |

HDR, VRR, direct scanout, multiple-card transactions, generic firmware Fn-lock, haptic actuation, screen capture and remote desktop are outside this proposed scope. Do not remove a failing in-scope gate by relabelling it an exclusion. If scope changes, record the rationale and what users should use instead.

**Next milestone:** complete one paired single-card Fedora laptop qualification (internal panel + external display; internal keyboard + USB keyboard + touchpad) with a fallback login, then fix the first observed recovery failure and rerun the same worksheet. Manual Orca needs a separate operator. See [hardware validation](HARDWARE_VALIDATION.md), [qualification](QUALIFICATION_0.10.md) and [release checklist](RELEASE_CHECKLIST.md).
