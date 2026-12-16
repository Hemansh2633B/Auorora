# Built-in widget API 1

The executable contract today is Rust's `aurora_core::panels::{Kind, Widget, Panel, API_VERSION}` and the bounded schema consumed by both shells. The host owns the surface. A widget is an instance below that surface, not an independent Wayland client or a second owner of a task. Instances have stable IDs within a panel and a kind registered in `Kind::ALL`. Each kind describes a display name, purpose, symbolic icon, minimum/preferred extent and an invalidation source. These are layout hints, not guaranteed widget allocation. Both panel orientations are permitted. Desktop placement is **not yet supported**.

```toml
widgets = [{ api = 1, id = "meeting-time", kind = "clock", hour12 = true }]
```

A missing `api` means 1. `hour12` belongs only to clock. An unsupported version, unknown property/kind, duplicate ID or duplicate kind in one panel rejects the proposal. The same kind may appear on several panels with different settings. Validation is shared by the editor, service, shells and config checker. There is no arbitrary payload, callback name or command line in this wire format.

| Kind | View, interaction and invalidation |
|---|---|
| `launcher` | Opens the existing application chooser on that output. Keyboard navigation stays in the chooser. |
| `tasks` | Text from compositor-owned state. GTK opens the cross-workspace overview; SCTK opens its task picker. Never activate from an unverified window title. |
| `pager` | Current workspace; GTK selector, compact next-workspace action in SCTK. |
| `desktop` | Existing GTK desktop links and workspace management; compact settings action on SCTK. |
| `clock` | Minute-driven text; GTK calendar popover. No per-widget ticking process. |
| `volume`, `network` | Share the shell's pre-existing status snapshot; open Audio or Network Settings for an authorized mutation. No made-up level on provider loss. GTK's legacy summary can also use GIO network availability (not SSID or internet connectivity). |
| `battery` | Shares the existing status feed. Shows charge if known and opens Power Settings. |
| `files`, `terminal`, `monitor`, `clipboard` | Open the corresponding Aurora application. The clipboard widget never fetches clipboard contents. |
| `trash` | Opens Files’ dedicated `trash:///` view. Refresh reads the system provider; emptying requires confirmation and is disabled for a truncated listing. No fallback that deletes local trash paths. |
| `minimize_all` | The compositor marks mapped windows on the active workspace that it minimized. Invoke again to restore that batch, without activating every member in turn. Individually restored, transferred, unmapped or closed windows no longer belong to the batch. This is not a temporary desktop peek. |
| `notifications` | Opens the registered notification center desktop entry; not a second notification daemon. |
| `tray` | GTK queries an **existing** StatusNotifierWatcher on opening the menu (max 16 rows; bounded reply, timeouts, no auto-start). Targets on the session bus are resolved to unique owners, rechecked on click, and activated using the fixed SNI method. Menu close cancels enumeration. This is not a full watcher, icon renderer or DBusMenu host. SCTK reports the limitation. |

**Lifecycle:** resolve matching definitions on output discovery → create role and children → invalidate on compositor snapshots, minute tick or existing service feed → unmap/drop on output loss. A shell restart reconstructs from validated configuration, never from cached Wayland handles. GTK tears down changed panel views when applying a profile; unchanged views and the background remain. Unavailable services must not turn into successful actions. Check focused names, selection, error strings and actual user-visible result in addition to roles.

### Two runnable Rust examples

`cargo run --locked -p aurora-core --example clock-widget` prints a typed first-party clock instance. `cargo run --locked -p aurora-core --example clock-dock` emits a complete **data-only panel preset** which can be inspected and used with `--config`. Neither example installs anything or obtains privileged handles. They are not demonstrations of untrusted native code execution.

### Third-party extensions: design gate, not a public execution ABI

Proposed manifest fields: publisher + stable ID, manifest/API major and minimum minor, declarative property schema, permitted placement and input events, requested capabilities and package digest. Reject unknown required capabilities or incompatible major before installation. Enabling a new permission after an upgrade requires fresh approval; disable/revert without losing the previous config.

Prefer a separate, sandboxed Rust host over loading a library in either shell or compositor. A separate process **alone is not a sandbox**. Before shipping: compare cold start, PSS and idle CPU to a Component Model host on the same runner; review filesystem, network, D-Bus, inherited FDs and resource enforcement. No new runtime adopted here. Design messages: `Hello(version)`, `Mount(instance,settings)`, bounded `Update(revision,data)`, `Action(token)`, `Invalidate`, `Unmount`. Host-rendered typed views only; no compositor socket, raw keyboard, DRM fd, screenshots or arbitrary commands. Use per-instance pending-update coalescing, enforced memory/message bounds, cancellable calls, crash budget and a disabled state after repeated failure. Uninstall cancels work, unmounts instances and revokes grants. Until isolation, denial/revocation and crash tests exist, third-party execution remains **BLOCKED**.
