# Documentation audit: 0.9 integration

**Baseline:** `34bc9b767d4358e55b31e71e7687f3f4283c619e` (merged PR #14). The starting inventory contained 393 tracked paths, including 76 Markdown files under `docs/`, plus the root README, CONTRIBUTING and icon README. All 79 Markdown files were included in the inventory and link review. Retaining a specialist guide with no edits is not a new test of its feature.

## Source cross-checks and corrections

| Question | Source checked | Correction or retained boundary |
|---|---|---|
| What builds? | Workspace and 17 crate manifests, lockfile, stable toolchain, CI feature flags | Separate Winit-only and default native profiles. Declared Rust version is not a tested minimum for the entire dependency graph. |
| Who owns what? | Smithay state/DRM backend, core policy, GTK/SCTK entry points, shell-common and UI helpers | Replace architectural proposals with current process/input diagrams; separate focus, file authority, shell restart and card lifetimes. Correct obsolete Python GUI and exclusive-focus descriptions. |
| What can I launch? | Application sources, desktop Exec/Icon/OnlyShowIn, D-Bus activation descriptors, supervisor resolution and RPM `%files` | Catalogue desktop IDs separately from executable names, standalone requirements and helper paths. Distinguish default SCTK from opt-in GTK file desktop. Preserve original artwork. |
| Which laptop actions work? | `function_row.rs`, binding definitions, native input/worker and GTK recorder, private provider and nested fixtures | Point operators to passive diagnostics and focused recording, readback and the blank physical worksheet. Do not infer firmware mode, privacy state or haptics. |
| What changes a login? | Native/integrated scripts, example profiles, session descriptor, Fedora spec, build/upgrade/install workflows | Base stages a descriptor; session owns the selectable copy; suite requires session. Includes both desktop identifiers, no default-login mutation or packaged systemd unit. |
| Which results apply now? | Merge history, all five push runs and per-job conclusions | Replace draft-candidate instructions and planned milestones with the [pinned ledger](QUALIFICATION_0.9.md), implementation matrix, limitations and release gates. Earlier measurements retain their revisions. |

## Repeat the verification

Use `git ls-files '*.md'` and `git ls-files docs/` to reproduce the inventory. The [index](README.md) separates current user paths from milestone records. Follow [development checks](DEVELOPMENT.md#verify-a-change) for the exact lint, shell, rustdoc, Clippy, workspace and RPM commands. The new offline link test checks local destinations and heading IDs, **not** external URLs, prose accuracy or rendered layout. Rust CI runs the checker/tests and shell syntax; native and nested jobs build docs; Fedora parses both spec configurations before building.

Local observations on the documentation worktree: rustfmt (`1.88.0` toolchain), shell syntax and Markdown validation ran here. Full locked check/test/doc could not resolve `gtk4-layer-shell` from the local offline cache; Clippy and `rpmspec` were not installed. Use provisioned CI for those results. Do not substitute successful checks on the integration merge for successful checks on the docs PR.

## Remaining release risks

Real GDM selection, actual native multi-output rollback and suspend recovery, a per-model function-row worksheet and manual Orca remain outstanding. Nested app/AT-SPI tests are useful precisely because their scope is bounded: they observe clients, controls and host pixels, not a laptop panel, spoken feedback or a device's physical state. See [limitations](KNOWN_LIMITATIONS.md) and the [release checklist](RELEASE_CHECKLIST.md).
