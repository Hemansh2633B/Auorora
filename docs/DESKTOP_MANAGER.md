# Desktop directory and ownership

`aurora-ui::desktop_dir` resolves the same path for Settings, Welcome and the GTK shell. Order: non-empty `shell.desktop_directory`, then `AURORA_DESKTOP_DIR`, then an explicit XDG desktop from `user-dirs.dirs`, then `$HOME/destcop`. Thus for home `/home/usr` the default is exactly **`/home/usr/destcop`**. Another user's home is not silently used. `$HOME` alone is rejected: disabling an XDG desktop should not show every home file. Profile changes take effect on shell restart/login. An unsafe explicit preference reports failure rather than redirecting writes elsewhere.

The directory opener walks absolute path components with `openat` and `NOFOLLOW`. Only a missing final component under the current home may be created under an owned parent with safe mode. The final directory must be owned, writable, searchable and not group/world-writable. New folders use the pinned descriptor and `mkdirat` without replacement. Replacing the directory invalidates actions; after restoring it restart the shell. Existing files are not migrated on a preference change.

The compositor owns stacking, output work areas, pointer hit testing and keyboard focus. Directory enumeration, menus and MIME launching belong to the GTK layer client, not KMS or the compositor event loop. SCTK remains a fallback without file icons.
