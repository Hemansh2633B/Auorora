# Aurora Security Model

## Application surfaces

Files caps directory/transfer state, never executes a filename as a shell command, and refuses to overwrite or follow source symlinks during copies. Trash and permanent deletion require user confirmation. FileManager1 can request local locations, not modifications. Terminal intentionally runs the user’s shell with normal user privileges; the emulator is not a sandbox and collects no input. Monitor reads no `cmdline` or environment and signals only revalidated same-UID pidfds. No new polkit rules, privileged service or compositor devices are exposed.

## 0.3 service boundaries

The profile service accepts bounded proposals for a fixed user-owned path, not command strings. wl_data_device owners stream to fds; history is user-initiated, size-bounded and volatile unless explicitly persisted. X11 uses a separate authenticated server. The display settings child receives a private fd only from the compositor keyboard binding; mode previews roll back on timeout. Portal FileChooser accepts sensitive calls from the current unique frontend owner and requires a visible choice. No capture API, Wi-Fi password store, PIN log or privileged Aurora helper exists. The system bus and its authorization agents decide privileged requests. Treat arbitrary programs running unconfined under the same UID as trusted peers, not as securely sandboxed applications.


## Native device boundary

Only the unprivileged compositor acquires card/input fds through libseat. Its server and shell reuse the same-user v1 control endpoint; no IPC verb opens a device or executes commands. Native startup requires an owned 0700 login runtime. Diagnostics read the process/sysfs inventory without opening a seat, reading input events or changing modes. Use a local active session: never chmod/chown DRM/input nodes or launch the compositor as root. `scripts/test-native-session.sh` requires explicit `--take-seat`; ordinary CI never switches a VT. [Revocation and teardown](SESSION_LIFECYCLE.md).

## Nested desktop preview · 0.1.0-alpha

The [v1 control channel](DESKTOP_SHELL.md) is local and same-user, not a privilege boundary. It exposes no exec operation. The supervisor refuses root. Wayland clients are limited to 64 simultaneous connections and 256 surfaces per client; role-specific limits also apply. Desktop entries launch only on explicit selection. Nothing here authenticates hostile applications of the same UID or provides a sandbox.


## 1. Security objectives

Aurora is a desktop environment and compositor. It handles application surfaces, input events, display access, session services, and user configuration. Security must be part of the architecture from the beginning.

Primary objectives:

- Keep the compositor and privileged system boundary small.
- Run user-facing components with the logged-in user's privileges.
- Validate client requests and IPC messages.
- Use system authorization services for privileged operations.
- Avoid logging sensitive user activity.
- Recover from non-critical component failure without granting extra privileges.

## 2. Threat model

Relevant threat sources include:

- Malformed or misbehaving Wayland clients.
- Malicious or compromised desktop applications.
- Untrusted configuration files.
- Forged or malformed local IPC requests.
- Compromised user-session services.
- Dependency vulnerabilities.
- Resource exhaustion through excessive windows, surfaces, buffers, or requests.
- Accidental privilege escalation in system integration code.

Aurora cannot defend against a fully compromised kernel, malicious firmware, or an attacker who already controls the user's account. These limits should be stated clearly.

The 0.0.2 prototype has functional nested-client tests, not a security review. It caps total tracked toplevel windows by default, but does not yet enforce per-client surface/buffer/request quotas, implement clipboard mediation, or provide direct-session privilege boundaries. Do not treat the prototype as hardened for hostile clients.

## 3. Privilege boundaries

- The compositor must not run as root during normal operation.
- Use logind or an appropriate seat-management implementation for device/session access.
- Do not create a custom privilege-escalation mechanism.
- Use polkit for operations requiring authorization.
- Separate privileged helpers from UI code if a narrowly scoped privileged operation is genuinely required.
- Keep privileged interfaces minimal, typed, and auditable.
- Avoid shelling out with user-controlled arguments.

## 4. Wayland client handling

- Validate protocol state transitions and object lifetimes.
- Respect protocol-defined limits and reject invalid requests safely.
- Bound memory and resource use per client where feasible.
- Handle client disconnects without crashing the compositor.
- Avoid exposing one client's private state to another.
- Treat client-provided titles, app IDs, metadata, and file paths as untrusted input.
- Do not assume an application identifier is proof of identity.

## 5. IPC security

- Restrict Unix socket access to the intended user/session.
- Validate message schemas and version fields.
- Set message-size limits and timeouts.
- Return explicit errors for malformed or unauthorized requests.
- Never provide a generic command-execution endpoint.
- Do not expose compositor internals or raw pointers.
- Do not treat a user-session D-Bus connection as authorization for privileged system actions.

## 6. Configuration and filesystem safety

- Resolve paths using XDG base-directory conventions.
- Do not execute configuration values.
- Validate numeric ranges, enum values, and path expectations.
- Write settings atomically.
- Avoid following unexpected symlinks for security-sensitive writes.
- Set restrictive permissions on private runtime sockets and state files.
- Do not store passwords, authentication tokens, or private keys in ordinary desktop configuration.
- Keep user-controlled strings out of format-string and shell-command contexts.

## 7. Logging and privacy

Never log:

- Keystroke contents.
- Clipboard contents.
- Passwords or authentication tokens.
- Private document contents.
- Full command lines when they may contain secrets.
- Sensitive screen or window contents.

Logs should focus on component lifecycle, errors, protocol failures, timing, and resource summaries. Provide a way to obtain diagnostics without exporting user content.

## 8. Dependencies and supply chain

- Prefer maintained upstream libraries.
- Review dependency licenses for GPL-3.0 compatibility.
- Track security advisories.
- Update vulnerable dependencies promptly after compatibility testing.
- Commit Cargo.lock for reproducible application builds.
- Avoid downloading and executing build-time scripts from unreviewed sources.
- Document native libraries and packaging provenance.

## 9. Session failure and recovery

- A shell crash should not terminate the compositor.
- A settings application crash should not lose unsaved configuration silently.
- Service restarts must be bounded to avoid restart loops.
- Session shutdown must close sockets and release device/session resources.
- A compositor crash must not leave the system in a state that requires unsafe manual recovery.

## 10. Security release checklist

- [ ] Compositor runs without root.
- [ ] No generic command-execution IPC exists.
- [ ] IPC messages are validated and size-bounded.
- [ ] Client disconnects and malformed requests are tested.
- [ ] polkit is used for privileged actions.
- [ ] Logs exclude clipboard and input contents.
- [ ] Configuration writes are atomic and permission-aware.
- [ ] Dependencies and licenses are reviewed.
- [ ] No secrets are committed.
- [ ] Known critical/high-severity issues are resolved or explicitly documented with mitigation.

Transfer staging and destination publication use a pinned destination directory and reject removal/replacement of the selected directory. No operation follows a symlink to copy or recursively erase its target. Process commands reject UID 0 and elevated effective UIDs as well as foreign, stale and special identities. File paths, window titles and process names are plain text, never Pango markup or shell fragments. The task picker receives only the active output/workspace's bounded live metadata, not application buffers.

For a desktop trial point `AURORA_DESKTOP_DIR` at a disposable directory as in the [preview guide](../README.md#try-the-gtk-desktop-without-changing-your-login). The preview’s private bus and profile do **not** confine an application’s filesystem access. Never run the compositor or its clients as root to bypass a seat, portal or file denial.

0.10 changes: the overview publishes bounded sanitized metadata only while open, not surface images. A row action includes the observed workspace, output and stable task ID; the compositor re-resolves membership before switching or mutating. Notification replacement IDs are scoped to the current unique daemon owner. The portal still requires the real frontend name owner at request/result boundaries. Documents and grants remain the public frontend's responsibility. No new screenshot interface or authorization shortcut is provided. These are scoped engineering checks, not a complete independent security sign-off.
