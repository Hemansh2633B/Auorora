# Application acceptance and reproduction

Start with an unprivileged checkout and the system headers in `.github/workflows/{applications,native,fedora}.yml`. Use the locked workspace:

```
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace --no-default-features
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' /usr/bin/python3 tests/apps/session.py --output /tmp/aurora-app-evidence --seconds 0
```

The graphical script **requires a disposable Xvfb**, not your real display. It creates its own home, folder, compositor, XDG runtime and buses. It uses GTK accessibility to observe an enumerated synthetic file, drives the create-folder dialog and verifies the resulting directory on disk. For Terminal it types into an actual shell, waits for a PID marker, tests interruption/EOF, and checks cleanup. The monitor gate waits for real collected data and toggles Pause. Frames are captured from the host framebuffer. A process that merely mapped is not counted as a usable application.

The separate `--seconds 1800` job repeats the contract, then samples per-app CPU ticks, PSS and fd counts. First 300 s idle; next 300 s workspace/task/input and file churn; remainder soak. `measurements.json` retains raw values and clock tick frequency. Control-ready and first observed pixel times are distinct. Synthetic sum excludes the host Xvfb/observer; inaccessible process totals must be reported as partial. This is not a battery run, disk-cache-cold benchmark, universal heap ceiling or hardware rendering qualification.

**0.3.3 failure investigation.** [Original Fedora run](https://github.com/Hemansh2633B/Auorora/actions/runs/49121978991): a transient Notifications `NameHasNoOwner` during the poll preceded successful `require`; it did not establish a daemon crash. The fatal call was the distribution **xdg-desktop-portal frontend** identifying an out-of-domain `gdbus` caller through `/proc/PID/root`, not Aurora's Settings implementation or FUSE. In the new fixture the pre-started observer enters one Landlock domain **before** forking the supervisor and GUI fixtures. No absolute Python or Python shebang execution is admitted. External test-driver forks are not session children. There is no procfs grant or portal identity override.

**Document export is a different test.** Fedora without `/dev/fuse` must still serve Settings; the test explicitly checks no document mount was established. On an Ubuntu VM with real `/dev/fuse`, `tests/services/document-grant.py` calls Documents.Add with an fd, grants read to a test app ID, verifies bytes through the mounted export and revokes/deletes it. [Passed at ce28722](https://github.com/Hemansh2633B/Auorora/actions/runs/49589830883/job/152703842454). Not a Flatpak security certification.

See [PR #11](https://github.com/Hemansh2633B/Auorora/pull/11) for SHA-specific pass/failure evidence and the remaining gaps. Never conflate a unit-test, source preview, installed RPM or real hardware result.

[Passed short nested suite at f1a18b1](https://github.com/Hemansh2633B/Auorora/actions/runs/49591608455/job/152710237816): real PTY size change, UTF-8, 15,000 lines, interrupt, EOF, child cleanup; Files mkdir; Monitor CPU delta and chart; all three closed and reopened. Reviewed thumbnails: [Files](evidence/0.4/review-files.jpg), [Terminal](evidence/0.4/review-terminal.jpg), [System Monitor](evidence/0.4/review-system-monitor.jpg). The debug source fixture is not an installed performance result. The [first Stage A retest](https://github.com/Hemansh2633B/Auorora/actions/runs/49588691686/job/152699670090) passed the previously failing public call, chooser, authenticated X11 and configd restart, then detected an absent status helper. A missing system bus must produce unknown status bytes, not an abort in the gio name-vanished trampoline. The regression uses a nonexistent bus socket, observes the initial four bytes, and closes the inherited peer to check normal exit.

**Candidate `eb63866`.** [Native workspace tests + docs](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807879/job/152718181828), [short application contract](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/job/152718180247), and [raw artifact](https://github.com/Hemansh2633B/Auorora/actions/runs/49593807711/artifacts/16904554529). In addition to the PTY checks, the fixture called FileManager1.ShowItems, observed the selection, copied 13 MiB through the graphical clipboard and compared contents. It canceled force termination then confirmed SIGTERM against its own `sleep` child. After four repeated warm open/close cycles per app, it selected the existing terminal via the live task picker and observed keyboard input reach its shell. Runtime removal and supervisor exit were checked. Reviewed images above are now from this job. This does not test a real removable disk, every input method, a full assistive-technology session or a physical GPU.
