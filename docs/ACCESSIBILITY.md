# Using Aurora with a keyboard or screen reader

**Choose the GTK shell if you need controls exposed to assistive technology.** In **Settings → Appearance**, select `gtk` as the desktop shell, save the profile, and use it at your next login. To try it without changing your login, use the [GTK preview](../README.md#try-the-gtk-desktop-without-changing-your-login).

The GTK shell exposes widgets through AT-SPI, the Linux interface used by screen readers such as Orca. The basic SCTK shell supports keyboard navigation but does **not** expose an AT-SPI tree for its panel and launcher. Neither keyboard support nor an automated accessibility-tree check establishes that a screen reader announces each control correctly.

## Navigate without a mouse

| Task | Default keys |
|---|---|
| Find an application | Press **Super+D**, type its name, select the result, and press **Enter**. Press **Escape** to dismiss the launcher. |
| Reach the GTK panel | Press **Super+F10** on the desired output. Use **Tab** and **Shift+Tab** between controls, **F6** and **Shift+F6** between panels, and **Escape** to leave panel navigation. |
| Return to a window | Press **Alt+Tab** to switch tasks. In the launcher, prefix a window search with `@` rather than searching installed applications. |
| Navigate Files | **Ctrl+L** focuses the location; **Ctrl+F** focuses the filter. |

**Super** is usually the key with the Windows logo. If a shortcut differs on your system, check [keyboard settings](KEYBOARD_SHORTCUTS.md). System Monitor supplies text values alongside its graphs; color is not the only way to read a measurement.

## Check a change to the interface

1. Using only the keyboard, open the changed control, activate it, cancel it, and return to the previous window. Verify where input actually goes next.
2. Repeat with larger text and a high-contrast theme. On a narrow output, check that the label, selection, and focus indicator remain distinguishable.
3. For a screen-reader change, listen with Orca. Record the spoken label, role, state, and focus transition. For example, after dismissing a launcher above Terminal, confirm that typing reaches the terminal rather than the hidden search field.

The [manual accessibility worksheet](SHELL_ACCESSIBILITY_TESTING.md) covers the panel, launcher, switcher, applications, and failure paths. Report the shell, Aurora revision, GTK and Orca versions, text scale, keys pressed, expected result, and actual result. Use a disposable document or prompt; do not include private terminal output or speech recordings.

**Release boundary:** no manual Orca sign-off for stable 1.0.1 is recorded here. Record keyboard, visual, and listening results separately on the installed release build. An older nested run is not evidence for that build.
