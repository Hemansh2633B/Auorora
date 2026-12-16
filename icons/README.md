# Aurora pixel icon set

The canonical Aurora icon family uses a hand-built 16 × 16 pixel grid in 64 × 64 SVG viewBoxes.

- Install destination: `/usr/share/icons/hicolor/scalable/apps/`.
- Stable desktop IDs: `org.aurora.Files`, `org.aurora.Terminal`, etc.
- Use hard-edged rectangle cells, a limited palette and a common night tile.
- No gradients or blur; preserve legibility at 16–32 px.
- The native SCTK launcher reads the hicolor assets and uses nearest-neighbour sampling to preserve pixel edges.
- Every first-party desktop entry must point at its matching Aurora icon ID.

See [the visual identity guide](../docs/BRAND_IDENTITY.md) for the palette, layout rules and icon inventory.
