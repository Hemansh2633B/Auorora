# Launcher registration and artwork

Both shells discover bounded XDG `applications/` entries through `aurora-shell-common::apps`. User entries shadow lower-priority IDs, including Hidden tombstones. The direct-program metadata reader handles localized names, keywords, TryExec and desktop visibility; not every third-party desktop-entry extension is supported. Files in the desktop folder are not additional trusted launcher registrations.

Files, Terminal, System Monitor, Settings and Welcome ship original SVGs in their owning RPM under `icons/hicolor/scalable/apps/`. Desktop `Icon` values use the basename without `.svg`. GTK uses the active icon theme and GIO application icon or generic fallback. Files uses content-type icons with a distinct symlink fallback. SCTK reads the canonical hicolor artwork and uses nearest-neighbour scaling; GTK can also use the user’s selected icon theme. See [Aurora visual identity](BRAND_IDENTITY.md).

Settings → Appearance accepts space-separated favorite desktop IDs, e.g. `org.aurora.Files.desktop org.aurora.Terminal.desktop`. The shells prioritize registered favorites at next login. Settings → Privacy can disable the GTK launcher's bounded, in-memory recent ranking. No disk history of window titles or document names. Installed theme/contrast appearance on 0.9 remains to be verified.
