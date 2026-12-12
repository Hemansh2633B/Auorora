# 0.3.3 process boundaries

The session is not a single Rust process. Losing Settings, a chooser, or a provider must not take down Smithay. The compositor still dispatches with calloop and the shell still uses SCTK. Neither links GTK or runs a new async executor.

| Binary / crate | Authority and lifetime | Integration in this draft |
|---|---|---|
| `aurora-configd` (`aurora-config-service`) | Session name owner, not root. Up to eight admitted calls; serial writers run blocking filesystem operations off the bus executor. The per-profile flock arbitrates across login buses. | Activated by installed Settings1 service file |
| `display-editor` | GTK4 client receives **only** the compositor-created datagram on fd 0. Inventory and try/keep/revert belong to the launching session. No D-Bus modesetting. | Compositor child, optional Settings RPM |
| `aurora-xwayland` | Owns listeners, authentication and the XWM child group. A private X display belongs to a launched client, not the user's global environment. | Optional Xwayland RPM, still needs Xwayland and satellite |
| `aurora-clipboard` | User-invoked regular GTK4 application. A selection-change notification cancels work; it never starts a transfer. One serial disk worker separates GTK from private file I/O. | Settings RPM |
| `aurora-notifications` | Session GIO name owner with volatile bounded history; GTK4 layer-shell overlay, no keyboard focus for a toast, destination-scoped action and close signals. | Notifications RPM; paired nested libnotify/GIO and AT-SPI tests |
| `aurora-portal` | zbus request dispatch, bounded channel to the GTK main context, four pending request handles maximum. Only the frontend may request an interactive chooser. | Installed portal split after public frontend and restart comparison |
| `aurora-settings` | GTK4 client holds a source snapshot (unique owner, revision, exact TOML), form and local edits. It proposes changes, never writes the profile. | Installed GTK4 profile and device editor; both source and installed launchers select the Rust app |

`aurora-core` owns schema validation. `aurora-ui` watches the session name, subscribes to `Changed` from its unique owner, cancels superseded reads and reports unavailability; it does not maintain another disk cache. Other clients must use the same service to write a profile. See [compatibility](DBUS_API_COMPATIBILITY.md) and [Python inventory](RUST_MIGRATION_AUDIT.md).

`aurora-system-services` uses GIO without GTK: unique-owner calls, a cancellable per owner, bounded reply size, coalesced signal invalidation and a view generation on each command permit. Views retain no privileged connection; operations request interactive authorization from the existing system service. A client-scoped `DisplayYesNo` agent and logind session actions/inhibitor are part of the Settings client. Power profile writes target the advertised UPower PowerProfiles owner and use existing interactive authorization. Mixer snapshots and control use bounded async `pactl` commands against the PipeWire endpoint. The Rust status helper is installed after its private-bus loss/restart comparison.
