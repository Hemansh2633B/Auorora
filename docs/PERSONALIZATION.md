# Make Aurora your desktop

Open **Aurora Settings → Appearance** (or run `aurora-settings Appearance`). The controls edit a draft. **Save profile** commits it to your user's profile; **Reload profile** discards your unsaved edits. No administrative privileges or session restart are needed to try another wallpaper.

| Choose | Result after saving |
|---|---|
| **Polar Lights**, **Alpine Lake**, **Ember Ridge** | Use that original landscape at every login. All outputs use the same selection, center-cropped to fit. |
| **Session artwork** | Let the session supervisor pick from the shipped collection once per login. A shell restart keeps that session's choice. |
| **Solid color** | Show the **Background** color without an image. |
| **Choose photo…** | Preview a local JPEG or PNG. Aurora remembers its absolute path; it does not move or copy the original into your profile. Keep the file there. A missing or unreadable image falls back to your background color. |
| **Pixel Night**, **Alpine Day**, **Ember** | Set scheme, accent, and background together. Fine-tune each before saving. Palettes do not change your photo, panels, shell choice, or installed GTK/icon theme. |

For a personal photo use a regular file, not a symlink, up to 32 MiB and 40 megapixels. Loading is asynchronous in the shell. **Session artwork** in a standalone shell without a supervisor image falls back to the background color. GTK high-contrast preferences take precedence over Aurora's application theme. Choosing a different **desktop shell** or **desktop folder** takes effect on the next login, not mid-session.

**Desktop files (GTK shell):** Toggle **Show desktop files** for a clear background, or set the icon size from 24 to 96 logical pixels. Hiding the grid does not move, unshare or delete any files. The background menu and launcher remain available. **Change icon size** on the background menu is a temporary session adjustment; use Appearance to save a preference.

**Arrange your workspace:** Open **Settings → Panels** to add a dock, move a panel to another edge, rearrange widgets or lock the layout. Add **Peek at desktop** to reveal the background without disturbing your stack of windows, or press **Super+Ctrl+D** with the default modifier. See the [panel guide](PANEL_SYSTEM.md) for per-output layouts.

**Preview without touching your login profile:** run `AURORA_GTK_SHELL=1 scripts/run-integrated-preview.sh` from a normal graphical session with the development dependencies installed. Omit `--config` to follow the preview's disposable Settings profile. An explicit `--config FILE` deliberately pins the shell to that file. Use a private `AURORA_DESKTOP_DIR` if experimenting with files; the profile isolation is not a filesystem sandbox.

**Recovery:** If another Settings window wins the save, reload before retrying. **Restore backup** restores the previous validated *whole profile*, not just its wallpaper. It asks for confirmation. Do not delete your config directory to undo a color choice.

For a hand-edited profile the equivalent is:

```toml
[shell]
wallpaper = "polar" # alpine, ember, solid, "" (session) or absolute photo path
theme = "dark"
accent = 0x5147ce
background = 0x0b0d1f
```

Omitting `wallpaper` preserves the earlier session-art behavior. The setting is additive on this build; older strict validators may reject the new key, so retain a pre-upgrade profile when testing a downgrade. Per-monitor wallpapers, slideshows, downloadable theme scripts and system-wide theme installation are not supported.
