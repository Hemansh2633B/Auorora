# Startup Applications (Aurora 0.11 development)

Startup applications run on **native login**, not on unlock, shell restart, directory change, monitor connection, compositor-only startup or nested preview. There is no removable-media autorun. Search **Settings → Startup Applications** by name, desktop filename, phase, origin or outcome. The next-login decision is separate from the current session record.

## Registry and overrides

The login registry reads the immediate `*.desktop` children of `$XDG_CONFIG_HOME/autostart` (default `~/.config/autostart`) then each absolute `$XDG_CONFIG_DIRS` component (default `/etc/xdg`), left to right. The first filename wins **before** parsing. A malformed, hidden or unsafe winner still shadows lower files. No merging. `NoDisplay=true` is not a login veto. The application menu continues to use XDG **data** directories. Both registries use the same locale selection, Exec validation, field-code expansion and executable checks.

`OnlyShowIn` and `NotShowIn` are case-sensitive desktop lists, compared with the colon-separated `XDG_CURRENT_DESKTOP`; specifying both is invalid. `TryExec` is an executable basename on PATH or an absolute path. `Hidden=true` disables the ID. GIO handles terminal and working-directory semantics. Ordinary entries run with validated no-document argv; `%k` is the winning filename. D-Bus applications use the filename stem as bus name, `org.freedesktop.Application.Activate` and its standard object path, with no Exec retry. Login is not a user input event; no synthetic focus or activation token is minted.

Disabling a system entry writes an exclusive, same-filename user mask. Enabling an untouched mask removes it. Editing a complete user entry changes only `Hidden`, retaining comments, translations and other groups using a version-checked replacement. Add selects a registered installed application and confirms a **copy** for next login, never a link to a random executable. Alternatively, **Add local executable…** lets you choose one executable file, not a command string. A second dialog shows its canonical path and defaults to Cancel. Saving rechecks the file identity, permissions and shared launcher policy; no arguments, URLs, set-ID files, or immediate execution. An existing same-name startup entry is never overwritten. Remove is limited to user entries marked by Aurora. Changed candidates are refused rather than overwritten. No startup lists in the profile database: profile presets/shell choices do not override the user's XDG decisions. Changes from other editors invalidate a background snapshot after a 180-ms debounce. Search and filters use the current snapshot without rescanning the filesystem. Refresh does not dispatch anything.

## KDE subset

| Key | Login behavior |
| --- | --- |
| `X-KDE-autostart-phase` | `0` / `BaseDesktop`, `1` / `DesktopServices`, `2` / `Applications`. Absent means Applications. Unknown values are reported, not guessed. All run **after** Aurora's own shell readiness. |
| `X-KDE-autostart-after` | One desktop **basename without `.desktop`** in the same phase. Dispatch it first when present. Not a bus-name wait, dependency installation, process lifetime or restart policy. Missing/filtered references do not block login. A detected cycle drops one ordering hint deterministically; entries depending on that cycle still wait for their own predecessor. Missing same-phase predecessors and broken cycles appear as `ordering_note` in the login report. |
| `X-KDE-autostart-condition` | `rcfile:group:key:true` or `:false`. Simple local config basenames, simple group/key names and boolean values only. Higher-priority setting wins; default applies if absent. No globals, path expansion, scripts, nested groups or immutable KConfig syntax. Unsupported or unsafe input fails closed. |

Aurora does **not** set `KDE` in its desktop names. A well-formed KDE-only entry is still filtered out. Other `X-KDE-autostart-*` keys and GNOME script-style conditions are not silently executed. This is login ordering, not Plasma's entire boot sequence, KSMServer restore or user shutdown scripts.

## Ownership, shutdown and privacy

The native supervisor starts first-party services after its own compositor's first KMS completion, then the chosen shell. A separate worker waits for the first GTK background tick or SCTK background buffer submission. One exclusive claim in the per-login 0700 state directory guards the snapshot. Failed readiness does not bring down the compositor. The shell-retry path never creates another claim. A fresh login has a fresh directory.

The actual systemd target is **`xdg-desktop-autostart.target`**, not `xdg-autostart.target`. Generating a unit does not start it. Aurora never starts that target, reloads the user's manager or enables/disables its generator. On an already-active graphical/autostart target, it defers instead of importing a second desktop environment or starting apps. Otherwise the worker:

1. Checks the current session bus and imports only named session/display/XDG variables, never `--all`. Does not replace PATH in the login shell. A private XWayland display/authority is used if already ready. Nested previews do not import the host environment or run the worker.
2. With a user manager, starts a unique `aurora-login@…target`, bound to `graphical-session.target`, not to the XDG autostart target. Examines each expected `app-…@autostart.service` through the manager. A loaded unit must be a generated unit for the same source, not stale, already handled this login or in flight. The supervisor stamps the start of native login on the monotonic clock; retained failures/exits from an earlier login are not counted as current attempts. Without a trustworthy stamp, Aurora errs on the side of not launching twice. Ordinary generated entries get **one** `StartUnit`; a D-Bus entry gets **Activate instead**, never both. Ambiguous ownership, jobs or activation failures do not cause a second launch. A generator that produced no unit is not an executor. Without a manager, validated entries use Aurora/GIO on the session bus. No session bus: fail closed.
3. Dispatches independent entries from a ready queue (default 3 concurrent, `AURORA_AUTOSTART_CONCURRENCY=1..8`). Each completed dispatch frees its slot immediately and releases its dependents. A phase waits for dispatch results, not application exits. Manager job observation and D-Bus calls have deadlines. No automatic retries. Discovery caps are 32 roots, 4096 directory items, 512 winning IDs, 64 KiB/entry and 128 dispatches/login. Unreadable higher-priority roots or overflow abort the snapshot rather than exposing shadowed programs.
4. At logout, cancel pending dispatch, TERM and then KILL only direct GIO children tracked by pidfd; ask systemd to stop the owned login-target instance. Generated units have `PartOf=graphical-session.target`. No kill by process name, guessed PID, terminal window, or D-Bus service owner. D-Bus applications and external targets retain their own lifetime; a daemon that deliberately forks away from a direct child is not adopted.

Linux `openat2` rejects symlinked config paths, including symlinked user entries. Entries must be regular files owned by root or the login UID, without group/other write permission, on a recognized local filesystem (ext, XFS, Btrfs, tmpfs, overlay, F2FS). Unknown, network and FUSE config mounts are denied. There is no mount scan. Like other desktops this is **not an application sandbox**: trusted executable programs can read files and start other programs. Hosts intentionally using network homes or symlink farms need a reviewed policy before opting in. Never run the dispatcher as root.

## Diagnostics

```
aurora-sessionctl autostart list
aurora-sessionctl autostart inspect example.desktop
aurora-sessionctl autostart validate
aurora-sessionctl autostart status
aurora-sessionctl autostart show-failures
aurora-sessionctl autostart skip example.desktop
```

`list` / `validate` are read-only JSON decisions, **not** a dry run of Exec. A nonzero exit indicates the registry itself could not be read safely. `status` requires the live login's state directory. `submitted` means activation request accepted, not a window; `running`/`exited` refer to an observed direct child; `started` is a manager observation, not ongoing monitoring of another manager. A pending systemd job is not a successful Exec. Private reports include entry ID, owner, timestamps and timing, never raw argv, bus payloads, application stdout or an environment dump. Missing report outside a login is expected. The CLI also supports `enable ID`, `disable ID`, `add-installed ID` and `remove ID`. `inspect` includes `this_login` alongside the effective entry. **Skip this login** (`skip ID`) races the worker for one exclusive dispatch reservation, without changing `Hidden` or signalling an application. It is too late once dispatch is reserved; this control cannot cancel an independently owned systemd target. The report includes direct child counts, peak tracked children, and worker peak RSS where available; `autostart.log` records elapsed worker shutdown in milliseconds. These are not total desktop resource or logout times. There is no interactive “start all again” button.

## References and test boundary

- [XDG Autostart §2](https://specifications.freedesktop.org/autostart/latest/), [Desktop Entry](https://specifications.freedesktop.org/desktop-entry/latest/) and [Base Directory](https://specifications.freedesktop.org/basedir/latest/).
- Plasma's [phase and condition reader](https://github.com/KDE/plasma-workspace/blob/1901d8f41b4445210a561b21a147991ce72023d8/startkde/plasmaautostart/plasmaautostart.cpp) and [same-phase scheduler](https://github.com/KDE/plasma-workspace/blob/1901d8f41b4445210a561b21a147991ce72023d8/startkde/plasma-session/autostart.cpp). Plasma accepts some malformed conditions; Aurora intentionally does not.
- [systemd generator](https://www.freedesktop.org/software/systemd/man/latest/systemd-xdg-autostart-generator.html) and [special targets](https://www.freedesktop.org/software/systemd/man/latest/systemd.special.html).
- [Qualification](COMPATIBILITY_TESTING.md#session-login-autostart). Concurrent independent desktops sharing one user bus, non-local config, late XWayland readiness and full KConfig are not certified. No physical-login or universal KDE compatibility claim.
