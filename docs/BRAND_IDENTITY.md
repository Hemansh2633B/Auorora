# Aurora visual identity — Polar Light

Aurora is a native Linux desktop environment. Its identity should feel calm, technical and memorable without turning the desktop into a neon showcase.

## Core idea

**Polar Light** is the visual metaphor: layered ribbons of light moving across a deep, quiet sky. The Aurora mark uses two flowing bands, a low horizon and one warm star. The mark must remain recognisable in monochrome and at panel-icon sizes.

## Palette

| Token | Hex | Use |
|---|---:|---|
| Polar Night | `#0B1021` | Deep canvas and icon background |
| Midnight Slate | `#17213D` | Raised surfaces |
| Aurora Mint | `#58E6C8` | Primary positive accent |
| Sky Blue | `#76BFFF` | Secondary light band |
| Northern Violet | `#B59AFF` | Tertiary light band |
| Starlight | `#FFE4A8` | Small, warm focal details |
| Mist | `#EDF5FF` | Primary light-surface text |
| Dusk Blue | `#91A8C8` | Secondary text |

The gradient is a brand accent, not a replacement for accessible semantic colours. GTK accessibility settings, user-selected themes and high-contrast modes take precedence over decorative chrome.

## Typography

Use the system UI sans-serif stack (Inter, Manrope, Noto Sans, then the platform default). Prefer medium weights for interface labels and bold weights only for product names and key hierarchy. Do not bundle fonts or force a font that is not installed.

## Icon construction

- Use the 512 × 512 viewBox and a generous rounded-square silhouette for app icons.
- Use one clear application metaphor per icon: folder, prompt, telemetry, controls, display, clipboard, bell, windows or portal.
- Keep strokes rounded and avoid fine detail that disappears below 24 px.
- Use the same background, outline treatment and polar-light gradient across the suite.
- The transparent standalone mark is for documentation, splash artwork and compositional use; app icons use their own background tile.
- Do not replace platform status symbols or semantic warning/success colours with decorative brand colours.

## Canonical assets

- `branding/aurora-mark.svg` — transparent standalone symbol.
- `branding/aurora-wordmark.svg` — project wordmark lockup.
- `icons/hicolor/scalable/apps/org.aurora.*.svg` — installed application and component icons.
- `icons/README.md` — icon naming and installation contract.

## Application mapping

| Desktop component | Icon ID |
|---|---|
| Aurora session / shell | `org.aurora.Aurora` |
| Aurora Files | `org.aurora.Files` |
| Aurora Terminal | `org.aurora.Terminal` |
| Aurora System Monitor | `org.aurora.SystemMonitor` |
| Aurora Settings | `org.aurora.Settings` |
| Display editor | `org.aurora.Display` |
| Clipboard History | `org.aurora.Clipboard` |
| Notification Center | `org.aurora.Notifications` |
| Compositor | `org.aurora.Compositor` |
| Portal | `org.aurora.Portal` |

## Change discipline

When adding a user-facing native app, add its SVG, choose its stable desktop ID, set the desktop entry's `Icon=` value to that ID, render the icon in the native launcher, and list the icon in the Fedora package manifest. Never silently fall back to a generic icon for a first-party Aurora app.
