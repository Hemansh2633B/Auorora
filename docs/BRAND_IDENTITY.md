# Aurora visual identity — Pixel World

Aurora's visual identity is a small, welcoming pixel world: a quiet midnight canvas, hand-built 8-bit symbols, and the feeling of exploring a friendly retro RPG menu.

## Creative direction

The visual language takes broad inspiration from the expressive pixel-art atmosphere of classic indie role-playing games. All Aurora artwork is original: no game characters, copied sprites, logos, maps, dialogue boxes, fonts or signature assets are reused.

## Palette

| Token | Hex | Use |
|---|---:|---|
| Night Ink | `#0B0D1F` | Primary icon and shell canvas |
| Deep Panel | `#10132A` | Raised icon surface |
| Pixel Outline | `#272B68` | Borders and silhouettes |
| Save-Point Violet | `#5147CE` | Main accent |
| Spell Violet | `#887BFF` | Highlight pixels |
| Starlight Cyan | `#36CDE8` | Secondary accent |
| Dialogue White | `#E8E7FF` | Foreground details |
| Star Gold | `#FFD982` | Small focal pixels |

## Pixel construction

- Source icons use a 16 × 16 logical grid in a 64 × 64 SVG viewBox.
- Each pixel is a hard-edged 4 × 4 SVG rectangle. Use `shape-rendering="crispEdges"`.
- Keep palette sizes small and silhouettes readable at 16, 24 and 32 physical pixels.
- Avoid gradients, blur, glows, soft shadows, rounded corners and anti-aliased curves.
- Use a common night tile and stepped frame, but give each app a distinct silhouette.
- The launcher uses nearest-neighbour pixel sampling when resizing icons. Shell selection tiles and GTK controls use square corners and crisp focus outlines.

## Desktop landscapes

Polar Lights, Alpine Lake, and Ember Ridge are original GPL-3.0-only pixel landscapes. The [offline generator](../branding/landscapes/render.py) reproduces the shipped PNGs without network or third-party image assets. Other images in a developer checkout are not part of the release artwork collection.

## Canonical artwork

- `branding/aurora-mark.svg` — standalone pixel mark.
- `branding/aurora-wordmark.svg` — pixel-letter wordmark and tagline.
- `icons/hicolor/scalable/apps/org.aurora.*.svg` — native app and component icons.
- `icons/README.md` — installation and naming contract.

## Application family

| Component | Visual metaphor |
|---|---|
| Aurora | Northern-light pixel ribbon and star |
| Files | Folder |
| Terminal | Command prompt |
| System Monitor | Live signal and display |
| Settings | Mechanical gear |
| Display | Multi-display layout |
| Clipboard | Saved page |
| Notifications | Bell |
| Compositor | Layered windows |
| Portal | Pixel archway |
| Welcome | Open guide and star |

## Accessibility and consistency

Pixel artwork is decorative; it must never replace textual labels, keyboard focus indicators or semantic status colours. GTK high-contrast and user-selected themes remain authoritative. Use a system monospace face by default for the RPG-menu feel, while allowing users to select another installed font; keep the pixel-letter logo as artwork only.
