# First login and Welcome

The settings split provides `aurora-welcome` and a searchable **Welcome to Aurora** entry. The experimental native supervisor starts `aurora-welcome --first-run` once, not on every shell retry. Back/Next navigates the shell, desktop directory, shortcuts and recovery pages. Open Settings launches the actual profile editor. Welcome does not silently apply a new shell or overwrite an existing profile.

Skip guide or Finish records `$XDG_STATE_HOME/aurora/welcome-0.9.done` (default `~/.local/state`). Closing the window without finishing leaves it eligible for another first-run launch. Starting `aurora-welcome` explicitly always opens the guide. A read-only state directory reports failure rather than claiming completion. Installed first-login/GDM usability and manual Orca: NOT RUN.

To revisit the guide without resetting the marker, launch **Welcome to Aurora** or run `aurora-welcome` in your graphical session. To try the file desktop first without editing your login profile, use the [disposable GTK preview](../README.md#try-the-gtk-desktop-without-changing-your-login).
