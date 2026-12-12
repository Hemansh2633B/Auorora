# GTK4 client conventions

Use native controls rather than painting an imitation of GTK. In the staged Settings editor, **Sections** toggles a sidebar of grouped navigation buttons; the sidebar collapses below 560 logical pixels, content scrolls independently, fields have visible labels above their controls, and the action area wraps instead of requiring one wide row. `aurora_ui::label_for` supplies both the visible label and a `LabelledBy` relation. The clipboard window and display editor use mnemonics. File selection uses GTK's own list, keyboard navigation and responses, with an operation name chosen by Aurora rather than by the requester.

- Keep the toolkit's scale, font metrics, focus ring and high-contrast theme. Do not communicate a denial, conflict or selected state by accent colour alone. Shared shell palette values live in `services/settings/design.toml`, not a second set of profile defaults.
- Loading, empty and unavailable are distinct. An empty history is not a failed read; an invalid configuration can be backed up and reset but cannot be overwritten by an ordinary Apply. Destructive confirmation defaults to Cancel.
- Delayed replies may not update a window after its owner, selection or capability changes. Do not run a nested blocking dialog loop; use `run_future` on the GTK context.
- Check the actual AT-SPI tree from another process, with a keyboard and a real toolkit window. A Rust widget label test alone does not qualify Orca, large text, high contrast, scaling or all languages. Those manual checks remain open.

`aurora_ui::Chrome` scopes appearance CSS to explicit Aurora window classes. It follows profile and toolkit theme changes, yields to high contrast, keeps the system font size, and does not interpolate unvalidated CSS from clients.
