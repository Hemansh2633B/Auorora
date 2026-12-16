# Desktop accessibility qualification

Run the staged-shell contract after a workspace build, using an isolated bus/display:

```sh
xvfb-run -a -s '-screen 0 1280x800x24 -nolisten tcp' /usr/bin/python3 tests/apps/session.py --shell-review --output /tmp/aurora-shell-review
```

The observer and shell share only the private test login. Assertions use visible accessible objects, a real launched terminal and actual PTY input after Escape. Panel removal and restoration are counted on the AT-SPI desktop; killing only the shell must leave the terminal alive. The three full-resolution captures are `gtk-panels.png`, `gtk-launcher.png`, `gtk-switcher.png`. A frame is not proof that its controls are accessible. The separate app suite continues to test Files, VTE and process actions. The legacy SHM shell has no GTK accessibility tree.

## Operator worksheet (not completed by CI)

In a disposable login with Orca installed, record commit, GTK/AT-SPI/Orca versions, theme, text scaling and output arrangement. Use synthetic files and a disposable process. Do not record speech or terminal contents without consent. Record heard label, role, state and focus before/after each action, **not** just whether a window appeared.

| Surface | Keyboard-only pass | Separate Orca listening pass |
|---|---|---|
| Panel | Navigate desktop controls; verify workspace and per-output identity | Applications, placement, selected workspace, clock and connectivity are distinguishable |
| Launcher | Open on each output; search, Down, Return; Escape without launching | Search has a name; result names/selection and launch errors are spoken |
| Switcher | Alt+Tab/Shift+Tab, arrows, cancel and confirm | Title, application and selection read; destroyed window cannot receive focus |
| Settings / display editor | Label associations, stage two connectors, let preview expire | Value, monitor, transaction state and return focus are understandable |
| Files / file chooser | Navigate folders, cancel transfer/chooser, collision handling | Current location, selected file, error and restored focus |
| Terminal | New tab, type, interrupt, close one tab | Tab name and terminal content reachable without trapping navigation |
| Monitor | Pause, filter, select an owned process and cancel termination | Row identity, textual metrics and safe confirmation default |
| Notification center | Open, navigate actions, dismiss, close | Sender, body, action names and focus restoration |

Repeat with HighContrast and enlarged text on narrow and mixed-scale outputs. Verify labels don't clip and that focus is visible without relying on accent colour. Repeat panel/switcher checks after shell restart and output reconnect. Record **PASS / FAIL / NOT RUN / NOT AVAILABLE** per surface and configuration, with limitations. Manual Orca and physical mixed-DPI review: **NOT RUN** here; no screen-reader certification is implied.

The short suite also exercises a second output arrangement: `--shell-review --contrast-bottom` requests HighContrast, 1.35× text scaling and bottom-edge panels. It checks the compositor's local work rectangle on **both** heads, then inspects the reserved pixel bands, opens real Files and Terminal and verifies two-way task selection and confirmed PTY input. Captures for the additional configuration are separate originals under `contrast-bottom/`; do not confuse these with an Orca recording or a physical mixed-scale test.

0.5 nested observation at `dab9af1`: AT-SPI identified both connector-named panels from the live shell PID, the focused Applications button and subsequent Tab target. Compositor layer focus was tested independently. The source fixture opened Monitor, Files and Terminal; after output recreation and shell replacement it saw both panel names and application controls again. This is not a listening test. **Manual Orca: NOT RUN.** See the [qualification ledger](QUALIFICATION_0.5.md) for the separate installed result.

For 0.8 repeat the installed two-output top and enlarged HighContrast bottom fixtures on the same candidate RPMs. Then use the hardware worksheet with Orca: record announcements, task order, selected output, Escape focus return and behaviour after reconnect. Automated AT-SPI names and focused-widget assertions cannot mark the manual speech or physical rows PASS. Manual Orca in the agent environment: **NOT RUN**.
