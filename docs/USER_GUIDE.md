# Your first session with Aurora

This guide is for **1.0.0-rc.1**. If you are trying Aurora for the first time, [open the desktop in a window](../README.md#try-the-gtk-desktop-without-changing-your-login). You can use the launcher, open a terminal, and change the preview’s appearance without selecting a different login session.

## Open your first application

1. Click inside the Aurora desktop so it receives your keyboard input.
2. Press **Super+D**. Super is usually the key with the Windows logo. The launcher opens on the active output.
3. Type **Aurora Terminal**, select the matching result, and press **Enter**. At the prompt, type `pwd` and press **Enter** to see the shell’s current directory.

Use the same steps to open **Aurora Files** or **Aurora Settings** if they are installed. Press **Escape** to close the launcher without opening anything. Keep the query plain when looking for applications: `@` searches windows instead. If Terminal is missing, use the [Terminal troubleshooting guide](TERMINAL.md#if-terminal-is-missing-from-superd).

## Make the desktop yours

In **Settings → Appearance**, select a wallpaper and color palette. Choose **Save profile** to apply the changes or **Reload profile** to discard them. In a session started with `--config FILE`, the shell uses that file instead of following the profile editor. See [Personalization](PERSONALIZATION.md) for photos, icon size, and recovery.

In **Settings → Panels**, add a dock or move widgets on an existing panel. Changes stay in the editor until you save. Removing a panel does not remove the launcher keyboard shortcut. See [Configure panels](PANEL_SYSTEM.md) for layouts on multiple outputs.

## Move between apps and workspaces

These are the default shortcuts. If yours differ, look in **Settings → Keyboard**.

| What you want to do | Shortcut |
|---|---|
| Find an app | **Super+D** |
| Switch between tasks | **Alt+Tab** |
| Go to workspace 1 through 9 | **Super+1** through **Super+9** (for configured workspaces) |
| See the desktop without minimizing your apps | **Super+Ctrl+D**; press it again to restore the view |
| Navigate the GTK panel by keyboard | **Super+F10**, then **Tab** to move and **Escape** to leave |

## End the preview or return to your previous desktop

Save your work first. In a nested preview, focus the **host terminal where you started the supervisor** and press **Ctrl+C**. Pressing Ctrl+C *inside Aurora Terminal* interrupts its foreground command instead. The integrated preview discards its temporary profile on exit; documents you saved outside its temporary directories remain on disk.

For a native Fedora login, keep your previous desktop installed and selectable. Read [session recovery](NATIVE_SESSION.md) before taking a physical seat. Aurora does not provide a screen locker, and the release candidate is not a qualified replacement for your only working login.
