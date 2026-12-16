# Aurora Terminal

Press **Super+D**, type **Aurora Terminal**, select it, and press **Enter**. You can also run `aurora-terminal` from an existing graphical session. If Terminal is already open, launching it again brings its window forward; use **Ctrl+Shift+T** for another tab.

## Work with tabs and text

| Task | Shortcut |
|---|---|
| Open a tab | **Ctrl+Shift+T** |
| Close the current tab | **Ctrl+Shift+W** |
| Copy selected text / paste | **Ctrl+Shift+C** / **Ctrl+Shift+V** |
| Search the current tab | **Ctrl+Shift+F**, type literal text, then **Enter** |
| Next / previous match | **F3** / **Shift+F3** |
| Increase / decrease text size | **Ctrl+Plus** / **Ctrl+Minus** |
| Restart an exited or failed shell | **Ctrl+Shift+R** |

**Ctrl+C is not Copy.** It sends an interrupt to the foreground job. Closing a tab can terminate its shell and interrupt work, so save or stop running jobs first. When a shell exits normally, its tab shows the exit status rather than restarting in a loop.

The **Actions** menu includes search, text size, clipboard controls, and a per-tab scrollback limit of 1,000 or 10,000 lines. Reducing that limit can discard older output. Terminal does not save a transcript; your shell can still maintain its own command history.

## If Terminal is missing from Super+D

| Where you are running Aurora | What to check |
|---|---|
| **Fedora login session or desktop suite** | Both include `aurora-desktop-terminal`. Run `rpm -q aurora-desktop-terminal` to check the package and `rpm -ql aurora-desktop-terminal` to list its files. Expect `/usr/bin/aurora-terminal` and `/usr/share/applications/org.aurora.Terminal.desktop`. |
| **Fedora base-only install** | Terminal is a separate package. With a matching candidate repository configured, install it with `sudo dnf install aurora-desktop-terminal`. For downloaded RPMs, follow the [local package instructions](FEDORA_INSTALLATION.md#install-the-suite). Reopen the launcher. |
| **Checkout session or preview** | Use `scripts/run-nested-session.sh`, `scripts/run-integrated-preview.sh`, or the native supervisor as appropriate. The checkout supervisors build Terminal and make its launcher available in that session. Starting only the compositor or shell binary does not register checkout apps. After updating an older checkout, stop the preview and start it again. |

If the package or checkout binary is present but the result is still missing, check for a user override at `${XDG_DATA_HOME:-$HOME/.local/share}/applications/org.aurora.Terminal.desktop`. An entry with `Hidden=true` or `NoDisplay=true` can intentionally remove it from search. Inspect the file before changing it; a package reinstall should not erase a personal choice. Do not run the desktop as root or create a second launcher to bypass the override.

## If the window opens but there is no prompt

Each tab runs a real shell through GTK4/VTE. Terminal prefers an absolute `$SHELL`, then the local account’s shell, then `/bin/sh`. A **Shell unavailable** message is a shell startup problem, not a missing launcher entry. Check that the selected shell exists and is executable. New tabs use the current tab’s reported local directory when available, otherwise your home directory.
