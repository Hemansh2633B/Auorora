# Working with desktop icons

Use the GTK shell. The file view appears on the lowest live compositor output ID; backgrounds/panels remain per output. Removing that head rehomes the one view rather than creating duplicate icons. Double-click or select and activate an item. Directories open in Files. A regular document opens through its GIO default handler. Symlinks, executable files, special files and desktop launchers are not executed by this view.

Right-click empty desktop space for New Folder, Open desktop in Files, sort order, size, hidden files, Refresh and paging. **New Folder** uses that literal name and refuses a collision; use Files to name it. Right-click an item to open it, inspect its name/type, or open its containing folder. Directory changes trigger a GIO monitor; reads are batched, only one read runs at a time, and each page has at most 96 widgets (8,192 enumerated entries maximum).

No free placement, saved per-output coordinates, desktop drop target or launcher-file trust dialog yet. Sort/size choices in the menu are per shell process. If the folder changes identity, don't infer that a stale grid is current; reopen after fixing the path in Settings.
