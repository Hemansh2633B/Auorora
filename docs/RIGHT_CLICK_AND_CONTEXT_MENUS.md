# Context menus and input ownership

`aurora_ui::context_menu` uses a local GTK button-3 gesture and Menu/Shift+F10 key controller; `item_menu` installs actions on the row rather than a process-global menu. GTK positions a popover relative to the click and handles dismissal. The GTK desktop background instead presents its action buttons inside its own layer, dismissing them on activation, Escape or focus loss. Icon menus still belong to their individual rows. No compositor-wide button-3 binding intercepts other clients.

| Target | Actions |
|---|---|
| GTK desktop background / icon | View controls and directory actions / Open, Properties, containing folder |
| Files folder / row | Create, Paste, Refresh / Copy, Cut, Rename, Trash, Properties for the clicked file; existing confirmation path |
| Active Terminal content / tab label | Copy, Paste, zoom / switch or close that tab |
| Monitor chart | Pause/resume the real sampling control |
| GTK chooser window row | Restore, minimize, snap, modes, tile/float, move output (requires another output) |

Client titlebar menus remain client-owned. General notification-row, server decoration and panel-widget menus and edge/focus/lifetime coverage are incomplete. Test with pointer and keyboard on each head, replace the target while a menu is open, and verify Escape restores focus and a third-party right click still reaches that client.
