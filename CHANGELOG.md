# Changelog

For the proposed stable version, see the [1.0.1 draft release notes and publication checklist](docs/RELEASE_1.0.1.md). The entries below describe development builds, not a published 1.0.1 release.

## 1.0.0-rc.1 — Personal desktop (candidate, not a stable tag)

- Checkout sessions now register Aurora Terminal for **Super+D** in both shells, using the same desktop entry as the Fedora Terminal package. Installing the Fedora login session also pulls in Terminal; the nested-only base remains independent.
- Settings → Appearance previews personal photos and offers three original landscapes, a solid background and three editable color palettes. Saving a default profile updates both shells without logging out. See [personalization and recovery](docs/PERSONALIZATION.md).
- Per-panel workspace labels and scrolling, a GTK Trash count, and Peek at Desktop without minimizing windows. Welcome links to the panel editor. **Save profile** distinguishes saving edits from switching shell at the next login.
- Both source archives and Fedora candidate RPMs ship only the curated Aurora wallpaper set. Candidate version and upgrade/install tooling now handle the 0.x → 1.x boundary. No stable tag, signed artifacts, hardware or manual accessibility qualification is implied.

## 0.11.0-dev.1 — panel and widget foundation (draft)

Validated panel collections and built-in widget instances in both shell clients; Settings panel editor, schema-1 compatibility and revision-checked schema-2 writes. See the [panel guide](docs/PANEL_SYSTEM.md) and [reference matrix](docs/PLASMA_FEATURE_PARITY.md). Not a Plasma dependency or a parity release.

Both launchers now use the shared desktop-entry registry and GIO dispatch. Files can browse supported remote resources read-only. The GTK shell adds StatusNotifier and media-player controls. The Rust portal supports file chooser choices and selecting an installed handler for OpenURI. A new sandbox file-open grant is read-only unless the user allows editing; existing permissions and unsandboxed host access are unchanged. See the [compatibility matrix](docs/COMPATIBILITY_MATRIX.md) for the limits of each interface. Fedora candidate artifacts carry a [per-package manifest](docs/FEDORA_INSTALLATION.md#verify-a-ci-candidate).

## 0.10.0-dev.1 — reliability development milestone

Request-specific portal concurrency checks, a metadata-only GTK task overview, native input turnover regressions and an installed upgrade gate from the merged 0.9 workspace. This development series does not expand the qualified hardware scope or declare 1.0 ready.

## 0.9.0-dev.1 — integrated experimental desktop

Merged in [PR #14](https://github.com/Hemansh2633B/Auorora/pull/14) at [34bc9b7](https://github.com/Hemansh2633B/Auorora/commit/34bc9b767d4358e55b31e71e7687f3f4283c619e). This is a development milestone, not a stable release tag.

- **Desktop:** optional GTK file desktop, monitored directory, safe local copies, saved icon order, background and item actions. The default SCTK shell remains available. The Pixel World [icon family](icons/README.md) integrated from [fb10657](https://github.com/Hemansh2633B/Auorora/commit/fb10657) identifies the first-party apps.
- **Window management:** minimize/restore, work-area snapping and workspace management use compositor policy, not independent GTK state.
- **Applications and settings:** Files, Terminal and System Monitor remain separately installable. Welcome, shell selection, desktop-folder preferences and device controls connect the login and installed app workflows.
- **Input:** configurable F1–F24/navigation and multimedia chords, a focused recorder, passive seat diagnostics, and provider-backed system actions. Unbound F-keys remain application keys.
- **Packaging:** optional Fedora session and suite split; installing applications alone need not add a login. RPM version `0.9.0~dev.1` corresponds to Cargo `0.9.0-dev.1`.

**Qualification boundary:** see the [merge ledger](docs/QUALIFICATION_0.9.md) and [limitations](docs/KNOWN_LIMITATIONS.md). No real-laptop firmware claim, GPU support matrix, manual Orca sign-off or battery-life claim follows from CI. Future entries should pin the merge/tag, summarize user-visible changes, and link qualification separately.
