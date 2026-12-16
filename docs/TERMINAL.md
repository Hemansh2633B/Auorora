# Aurora Terminal

Install `aurora-desktop-terminal` and launch `aurora-terminal`. Each tab has a VTE terminal and PTY. The first starts in the launching working directory. New tabs use a reported local current-directory URI when available, otherwise Home. Shell selection prefers absolute `$SHELL`, then the local passwd entry, then `/bin/sh`. VTE receives an executable and login `argv[0]`, not `sh -c` text. Locale and home are inherited; the child gets `TERM=xterm-256color` and `COLORTERM=truecolor`.

| Shortcut | Action |
|---|---|
| Ctrl+Shift+T / W | New / close tab |
| Ctrl+Shift+C / V | Copy selection / paste |
| Ctrl+Shift+F | Focus literal search; Enter advances |
| Ctrl+Plus / Minus | Increase / decrease terminal font size |
| Ctrl+Shift+R | Restart an exited or failed shell |

Ctrl+C is PTY interrupt, not Copy. EOF exits the shell; the tab displays exit status instead of a respawn loop. Closing drops the terminal/PTy; independently daemonized jobs are not a supervised application tree. Aurora does not record commands, terminal contents or scrollback. Search is bounded to 4 KiB input. GTK4/VTE, locale, a reachable graphical session and an executable login shell are required. Missing or invalid shells produce a tab error. No custom escape parser, remote shell facility or persistent transcript.

The **Actions** menu also exposes restart, clipboard, text sizing, previous/next search match and per-tab scrollback limits (1,000 or 10,000 lines). **F3 / Shift+F3** step through matches. Escape from the search entry returns focus to the terminal. Changing the scrollback limit can discard older output; no output is written to disk.

**Check function-key forwarding:** with the terminal tab focused, use a foreground program with a known function-key shortcut. Close the Settings recorder before trying it. If a media symbol was emitted instead, the printed F-key legend does not identify the event; see [input diagnostics](INPUT_DIAGNOSTICS.md).
