# Aurora application icon set

The **Polar Light** icon family is the canonical icon set for Aurora-native applications and session components.

- Source artwork: SVG, viewBox 512 × 512, no external image or font dependencies.
- Install destination: `/usr/share/icons/hicolor/scalable/apps/`.
- Desktop entry names use stable reverse-DNS IDs such as `org.aurora.Files`.
- The common midnight surface, polar-light gradient and restrained warm highlight identify the suite; each glyph remains distinct at small sizes.
- Keep icon filenames aligned with the `Icon=` key in the corresponding desktop entry.

The native launcher loads these SVG icons from the hicolor scalable app directory and scales them into its SHM surface. If the local GdkPixbuf SVG loader is unavailable, the launcher retains its text fallback and desktop integration continues to use the system icon theme.
