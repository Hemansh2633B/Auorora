# Using the 0.9 development desktop

Start in a [disposable nested preview](../README.md#try-the-gtk-desktop-without-changing-your-login) before trying the [experimental login](NATIVE_SESSION.md). The merged 0.9 desktop is a development build, not a qualified release. Keep your existing desktop installed.

1. In **Settings → Appearance**, choose `gtk` to use the file desktop and graphical launcher. Save for next login. Choose `sctk` for the basic shell. The default is still SCTK. [Welcome](FIRST_RUN.md) introduces both.
2. Press **Super+D** to find an app. GTK searches names, descriptions and categories; type `@` to search windows on the current workspace/output. Press Return to activate or Escape to dismiss. See [application registration](APP_ICONS_AND_THEMES.md).
3. In GTK, click the clock for a calendar. Use the panel workspace selector to switch, and Desktop → Files, Terminal, System Monitor, Notifications or Settings to open a first-party app. Super+F10 requests keyboard focus on the panel. Tab traverses controls.
4. [Desktop files](DESKTOP_ICONS.md) live in a real directory. For copying, renaming, trash and transfer history use Files. Copy then paste; when a destination already exists, select **Keep both on conflict** or cancel. Permanent deletion is a separate confirmed operation. Never test on irreplaceable data.
5. Use **Alt+Tab** to recover a [minimized window](WINDOW_MANAGER_0.9.md). A terminal tab runs a real shell; closing a tab can end its job. In Monitor pause sampling before inspecting a snapshot; confirm the identity of a process before terminating it.
6. Settings → Session shows power commands when login1 allows them; confirm before acting. A missing service is not a successful action. There is no Aurora screen locker. See [input](INPUT_AND_TOUCHPAD.md) and [backlight](KEYBOARD_BACKLIGHT.md) for hardware limits.

To recover from a bad shell choice, leave the preview or log in to your previous desktop. Start `aurora-settings` as yourself and select SCTK for next login; do not delete your desktop directory. See [session recovery](NATIVE_SESSION.md) if the compositor itself exits. For the settings that persist across a login versus the window actions that do not, see [window placement](WINDOW_MANAGER_0.9.md).

Check [qualification](QUALIFICATION_0.9.md) before relying on any of these paths for a daily login.

For function-row behavior see [laptop keys](LAPTOP_FUNCTION_KEYS.md), [rebinding shortcuts](KEYBOARD_SHORTCUTS.md) and [safe input diagnostics](INPUT_DIAGNOSTICS.md). Start with the focused probe if the printed F-key legend and application behavior differ.

**On the 0.10 development build**, GTK's Desktop → **Task overview**, or **Show all workspaces** in the launcher, lists up to 40 mapped windows by workspace/output. Home and the arrow keys select a row; Return activates/restores it on its workspace. The row menu offers move and follow operations. A vanished window cannot be activated by its old ID. The overview uses text rather than thumbnails. Alt+Tab retains the current-workspace switcher; SCTK does not gain a widget overview.
