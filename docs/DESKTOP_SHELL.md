# Desktop shell and launcher

## Native session integration

The same shell executable binds the same Wayland globals and v1 control endpoint in either session. It does not inspect DRM, libseat, modeset fds or host window dimensions. The native supervisor waits for its compositor's readiness and validates the matching sockets before starting the shell. Per-monitor panels and backgrounds on hardware still require [physical validation](HARDWARE_VALIDATION.md); only the nested framebuffer suite has verified their pixels.

`aurora-shell` is a separate SCTK 0.19.2 process. Each announced output gets a background and a panel with a positive exclusive zone. The shell draws XRGB SHM buffers using shared foreground, muted, accent, hover and panel colors. System DejaVu/Noto/Liberation fonts are tried with a size cap; a bitmap fallback does not require a font service. Configure, input, snapshot and clock changes invalidate panes; the clock wakes at the next UTC minute rather than an animation timer. Closing/killing the shell removes its roles, not ordinary applications. On a lost compositor connection the shell retries.

Click Aurora or press **Super+D** for the selected output's overlay. Type to filter names, comments, generic names and keywords. Up/Down select; Return launches; Escape dismisses. The scanner reads `applications` below `XDG_DATA_HOME` then `XDG_DATA_DIRS` (standard defaults); a higher-priority desktop ID shadows lower copies, including Hidden entries. OnlyShowIn/NotShowIn, NoDisplay, executable TryExec and Application type are checked. Terminal-only entries, actions and D-Bus activation are not implemented. The launcher uses direct `Command` argv, not shell expansion; `%c`, `%i`, `%k` and `%%` are supported and file/URL arguments are omitted when there is no document. Unsupported codes reject the entry. This does **not** make installed executables safe: only install trusted desktop entries.

## Control v1

A private Unix **datagram** side channel keeps shell UI out of compositor policy. Wayland carries buffers, output metadata, layer configure and input. The compositor accepts a single current subscriber path inside the private runtime directory, validates the version, workspace and output ID and handles at most 16 small requests per dispatch. `1 hello` subscribes and forces an initial snapshot. `1 workspace N` and `1 launcher ID` (0 = close) request changes. On change the server sends `1 state WORKSPACE LAUNCHER` followed by `id:name:x:y:width:height:scale` records. It does not accept paths to execute, environment updates or key injection. It is not an authentication boundary against other processes of the same user with runtime-directory access.

## 0.5 development

The SCTK description above is the default fallback. The opt-in [GTK4 shell](GTK4_SHELL.md) uses widgets rather than the SHM panel. In 0.9 both clients consume the shared `aurora-shell-common` desktop-entry catalogue.
