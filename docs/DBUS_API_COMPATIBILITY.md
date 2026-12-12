# Bus compatibility contract

`org.aurora.Settings1` at `/org/aurora/Settings1` is session-scoped. Method signatures, **not** the choice of GIO versus zbus, specify compatibility:

| Call | Return / effect |
|---|---|
| `Read()` | `s revision, s text, b valid`. Missing file uses revision `absent`; existing file uses its byte SHA-256. Invalid contents do not become an editable valid proposal. |
| `Apply(s revision, s text)` | New revision `s`; validate, back up, replace and emit `Changed(s revision)`. Stale proposal rejected. |
| `Reset(s revision)` | New revision; retained backup includes the prior bytes, including corrupt input. |
| `RestoreBackup(s revision)` | New revision only when the backup is valid; retain displaced bytes separately. |

`org.aurora.Settings1.Rejected`, `.Unavailable`, and `org.freedesktop.DBus.Error.LimitsExceeded` are not success. Treat `Changed` as invalidation, not the profile itself. Never retry a mutation on a new owner just because its well-known name is identical. `scripts/test-settings.sh` drives the same activated file fixture twice, including concurrent Apply, malformed input and explicit restoration.

The installed `org.freedesktop.impl.portal.desktop.aurora` implements the backend, **not** `org.freedesktop.portal.Desktop`. `OpenFile/SaveFile(osssa{sv}) → ua{sv}`: success 0 with explicitly selected native URIs, cancel 1, failure 2. `SaveFiles` and unsupported options are not silently accepted. A request handle is not an authorization token. Close is scoped to the frontend's unique name. Public appearance `Read`, `ReadAll` and `SettingChanged` carry scheme/accent only. No Screenshot/ScreenCast interface. URI selection alone does not grant a sandbox file descriptor or document.

The installed Rust notification center retains the notification API; the native Settings client uses the same Settings1 API and existing system policy. The editor's fd protocol and shell status stream are intentionally **not** new public bus interfaces. See [test results](MIGRATION_TEST_RESULTS.md) before treating a candidate as interchangeable.
