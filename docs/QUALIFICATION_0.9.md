# 0.9 merge qualification — experimental, not release sign-off

**Revision:** [`34bc9b767d4358e55b31e71e7687f3f4283c619e`](https://github.com/Hemansh2633B/Auorora/commit/34bc9b767d4358e55b31e71e7687f3f4283c619e), the merge of [PR #14](https://github.com/Hemansh2633B/Auorora/pull/14) into `main`. Cargo `0.9.0-dev.1`; Fedora spec `0.9.0~dev.1-1%{?dist}`. This ledger covers push runs on that merge, **not** the PR candidate, the documentation PR head, or a later release tag.

PASS/FAIL refer to completed checks; PENDING means no terminal conclusion at inspection. NOT RUN means no observation; NOT AVAILABLE means the interface/environment is absent. Job links give the current upstream record if a snapshot is pending.

## Automated jobs on the merge

| Workflow | Run status | Job and status | What the fixture checks (not physical qualification) |
|---|---|---|---|
| [Fedora package](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293094) | PENDING | [rpm](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293094/job/153230352005) · PENDING | Offline build of vendored dependencies, payload listing and RPM artifact. |
| [Fedora package](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293094) | PENDING | base-install · PENDING | Base ownership and no selectable session; independent app installs. No job conclusion returned yet. |
| [Fedora package](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293094) | PENDING | installed · PENDING | Installed suite, descriptor and helper paths; graphical session on virtual outputs. No job conclusion returned yet. |
| [Fedora package](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293094) | PENDING | upgrade · PENDING | Upgrade/removal across versions with synthetic profile and files. No job conclusion returned yet. |
| [Native backend](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293098) | PASS | [native](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293098/job/153230351229) · PASS | Native-feature workspace build/tests, Clippy, rustdoc and seat diagnostics; no physical connector. |
| [Desktop services](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293104) | PASS | [laptop-controls](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293104/job/153230351251) · PASS | Private provider buses and Rust function-row hotkey worker. |
| [Desktop services](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293104) | PASS | [portal](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293104/job/153230351645) · PASS | Reference portal backend, clipboard, provider turnover and virtual audio. |
| [Desktop services](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293104) | PASS | [document-grant](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293104/job/153230351796) · PASS | Document portal grant and revocation in a controlled environment. |
| [Rust CI](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293116) | PENDING | [Rust checks (stable)](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293116/job/153230351956) · PENDING | Winit-only workspace, Clippy, tests, rustdoc, recorder, nested clients, supervision and service soak. |
| [Native application suite](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142) | PENDING | [Wayland suite (1800s)](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142/job/153230351776) · PENDING | SCTK nested soak; not an installed laptop workload. |
| [Native application suite](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142) | PENDING | [GTK desktop soak (1800s)](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142/job/153230352360) · PENDING | GTK nested soak with activity and recovery resource samples. |
| [Native application suite](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142) | PENDING | [Wayland suite (0s)](https://github.com/Hemansh2633B/Auorora/actions/runs/49741293142/job/153230352414) · PASS | Rendered app actions, error paths and GTK shell review via AT-SPI. |

## Keyboard, GTK and accessibility coverage

- **Keyboard:** Rust CI’s focused recorder and nested XKB function-row fixtures exercise software key delivery and shortcut inhibition. Native tests model multiple devices and removal. The services run exercises worker/provider behavior. None emits a physical Fn event or observes firmware state.
- **GTK shell:** the short applications job checks per-output panels, launcher, window chooser and file-desktop actions; Fedora’s installed job is a separate payload gate. Real host pixels in Xvfb are not DRM scanout.
- **Automated AT-SPI:** the short job inspects live GTK objects and drives controls; an accessible tree does not prove the correct words are spoken. SCTK has no equivalent widget tree.
- **Soak:** read both named 1800-second job conclusions above. A passing short job is not a long run. The measurements are workload-specific; no matched cross-version battery or physical presentation comparison is recorded.

## Manual and physical gates

| Gate | Status | Evidence needed |
|---|---|---|
| Native physical session | NOT RUN | Real login/exit, VT switch, connected outputs, visible rollback and suspend/wake with input recovery on a recorded driver and kernel. Use [hardware validation](HARDWARE_VALIDATION.md). |
| Laptop keyboard and controls | NOT RUN | Complete the [per-machine F1–F12 worksheet](LAPTOP_FUNCTION_KEYS.md#physical-qualification); compare actual levels, lock state and external keyboard removal/reconnect. No model qualified. |
| Manual Orca | NOT RUN | Record spoken navigation, focus return and names in the [operator worksheet](SHELL_ACCESSIBILITY_TESTING.md), plus contrast and large-text observations. |
| Haptic actuation | NOT AVAILABLE | No supported control path in this build; not a claim about every touchpad. |

## Earlier evidence

[0.8 qualification](QUALIFICATION_0.8.md) and the [0.9 starting audit](USABILITY_AUDIT_0.9.md) are historical. PR #14 candidate `74767e54cdb580f4feaa6b1b6306f55a0997df1f` has separate [Rust CI](https://github.com/Hemansh2633B/Auorora/actions/runs/49738520216); its retries neither pass nor fail the merge. When qualifying a release, start a fresh [release checklist](RELEASE_CHECKLIST.md) against the actual release artifacts.
