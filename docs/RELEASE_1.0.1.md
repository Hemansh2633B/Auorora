# Aurora 1.0.1 stable-release preparation

**Status:** preparation guide only — not a release sign-off.

**Audit date:** 16 December 2026.

**Requested target:** 1.0.1 stable.

**Version at audit:** 0.11.0-dev.1.

**Proposed workspace version on this branch:** `1.0.0-rc.1` (not a stable tag).

This document defines the work required before Aurora can be published as a stable 1.0.1 release. It intentionally distinguishes the requested release target from the state of the repository today. The documentation work does not change package versions, qualify hardware, create release artifacts or publish a tag.

## Repository facts at the time of audit

| Item | Observed state |
|---|---|
| Default branch | `main` |
| Audited main commit | `ecd2294fb81524a2a6393200217698328ac2f74c` |
| Cargo workspace version | `0.11.0-dev.1` |
| Published GitHub release/tag visible | `ALPHA`, named `alpha 0.3.2` |
| `1.0.0` / `1.0.1` tag or release | Not present in the repository metadata inspected |
| Dedicated release-publishing workflow | Not present; current workflows cover CI, native, services, applications and Fedora candidate builds |
| Physical platform qualification | Not established by this documentation audit |
| Manual Orca sign-off | Not established by this documentation audit |

These are observations of the repository metadata, not a claim that no other release record exists outside this repository. Re-check them before the release is cut.

## Resolve the version sequence first

Under normal semantic versioning, `1.0.1` is a patch release following `1.0.0`. The repository history inspected for this guide contains no `1.0.0` release or tag. Before changing package versions, the maintainer must establish one of the following:

- The `1.0.0` stable release exists elsewhere and its canonical tag, source revision and release notes can be linked; or
- `1.0.0` is intentionally skipped, with the reason and version history recorded in the release notes.

Do not silently publish `1.0.1` as the first stable release. If the project has not previously made a 1.0.0 release, decide whether the intended first stable version should instead be `1.0.0`. The requested target remains 1.0.1 in this preparation document until the maintainer resolves that decision.

## Release principles

- A release is one immutable source revision and one identifiable set of build artifacts.
- Every pass must refer to the exact candidate commit and the exact package artifacts that were tested.
- A build, unit test, nested preview or synthetic fixture does not qualify physical hardware.
- Automated accessibility checks do not replace keyboard-only and manual screen-reader observation.
- Missing hardware, unavailable services and unperformed procedures must be recorded as **NOT RUN**, not as passes.
- Stable documentation must describe supported behavior and explicit exclusions; it must not promise future parity with KDE Plasma or other desktops as if it already existed.

## Gate 1 — Release identity and version consistency

- [ ] Resolve the `1.0.0` to `1.0.1` release-history question above.
- [ ] Select and review one release-candidate commit. Record its full SHA.
- [ ] Update the workspace version and every package that does not inherit it; verify all published binaries and package metadata report the same release version.
- [ ] Update Fedora RPM `Version` / `Release`, desktop metadata, CLI version output, documentation references, artifact names and release notes where applicable.
- [ ] Check that the committed `Cargo.lock` corresponds to the release manifests.
- [ ] Run `cargo metadata --locked --format-version 1` and inspect the package names, versions, features and targets.
- [ ] Confirm that development suffixes such as `-dev.1`, `~dev` or candidate labels are absent from stable artifacts.
- [ ] Decide the canonical tag format and use it consistently. Record the tag target commit and do not move a published tag.

## Gate 2 — Build, tests and reproducibility

- [ ] Run formatting, workspace checks, Clippy, tests and rustdoc for the exact release SHA and all supported feature profiles.
- [ ] Run the CI, native, services, applications and Fedora workflows on that exact SHA.
- [ ] Inspect failed, skipped and cancelled jobs; resolve release-blocking failures or document an approved, narrowly scoped exclusion.
- [ ] Record toolchain, distribution, native build dependencies, workflow run URLs and job results.
- [ ] Rebuild the release packages from the pinned commit and lockfile. Record artifact hashes.
- [ ] Confirm that build scripts do not fetch unpinned executable content or depend on undeclared machine-local files.

Use the commands in [Development](DEVELOPMENT.md) and the workflows in [`.github/workflows`](../.github/workflows). A workflow result from another commit is not a substitute.

### Launcher acceptance before promotion

Run this on the proposed release revision, not on a previous successful build. Record the SHA, package versions (or checkout command), shell, and observed result.

- [ ] In both the default SCTK shell and the GTK shell, press **Super+D**, search for **Aurora Terminal**, press **Enter**, and run `pwd`. A matching row alone does not prove the app can launch.
- [ ] Repeat in a checkout session without a system-installed Aurora Terminal, then on the installed Fedora login session and desktop suite without the checkout on `PATH`.
- [ ] Verify the base-only install does not advertise an uninstalled Terminal. Install just `aurora-desktop-terminal`, reopen the launcher, and repeat the launch check.
- [ ] Verify a user `Hidden=true` override suppresses the packaged entry; perform this check only in a disposable XDG data directory.

**Decision:** retain candidate status until the exact-build software, hardware, and accessibility gates have recorded results. Version consistency and successful documentation checks are not release sign-off.

## Gate 3 — Packaging, install, upgrade and removal

- [ ] Build the complete RPM set from one source revision and verify package metadata and payload manifests.
- [ ] Test a clean base install, individual application installs, the full suite and the optional session package.
- [ ] Verify that installing applications alone does not add or select the Aurora login session.
- [ ] Test upgrade from the actual previous stable package set, not a synthetic version label.
- [ ] Verify user configuration and data survive the supported upgrade path.
- [ ] Test removal, interrupted transactions and recovery from partial installation.
- [ ] Verify desktop entries, icons, D-Bus activation files, portal descriptors, systemd units, helper paths and file ownership.
- [ ] Install and exercise the exact packages built for the candidate; a source-tree launch is not installed-package verification.

Use the [Fedora installation guide](FEDORA_INSTALLATION.md) and inspect the [Fedora packaging specification](../packaging/fedora/aurora.spec).

## Gate 4 — Native session and hardware support

The proposed first native scope in [Road to 1.0](ROAD_TO_1.0.md) is a Fedora 44 local, unprivileged session using libseat and one atomic DRM card, with explicitly named tested hardware and output/input configurations. This is a proposed boundary, not a list of already-qualified devices.

- [ ] Publish the exact distribution, kernel, GPU class, kernel driver, seat provider and tested device/output configurations.
- [ ] Complete the [hardware validation procedure](HARDWARE_VALIDATION.md) on each configuration included in the support statement.
- [ ] Observe readable physical frames and real input; do not infer them from connector inventory, successful ioctls or a nested window.
- [ ] Test hotplug, output removal, rollback, VT switching, suspend/resume, input removal/reconnect and session exit.
- [ ] Verify the user can return to a known-working login after startup, compositor or shell failure.
- [ ] Record operator, date, exact commit, machine configuration, expected result, observed result and evidence reference for each procedure.
- [ ] Keep untested devices and procedures outside the supported matrix.

Do not claim general GPU, multi-GPU, HDR, VRR, direct-scanout, universal Fn-lock or laptop haptic support unless each claim has implementation and qualification evidence.

## Gate 5 — Applications and interoperability

- [ ] Run the installed application tests for Files, Terminal, System Monitor, Settings, Welcome, Notifications and the supported shell configuration.
- [ ] Test ordinary success paths and failure paths: cancellation, invalid input, stale identity, process exit, service owner loss and permission denial.
- [ ] Re-run the compatibility matrix for the release packages and list the exact toolkit, portal, layer-shell and XWayland scope.
- [ ] Identify unsupported applications and protocols in user-facing documentation.
- [ ] Verify shell replacement does not unintentionally terminate application clients and that shutdown cleans up owned processes and sockets.

The [compatibility matrix](COMPATIBILITY_MATRIX.md) is a scope document, not a universal compatibility guarantee.

## Gate 6 — Security and privacy

- [ ] Review compositor, portal, session, process, file and device authority boundaries.
- [ ] Verify user-facing processes run without root and privileged operations use the existing system authorization mechanisms.
- [ ] Review IPC schemas, message bounds, sender identity, timeouts, cancellation, owner turnover and cleanup.
- [ ] Verify logs and diagnostics do not expose keystrokes, clipboard contents, credentials or private document contents.
- [ ] Review dependencies, licences, notices and third-party assets for compatibility with GPL-3.0-only.
- [ ] Check dependency advisories and resolve known release-blocking vulnerabilities.
- [ ] Confirm vulnerability reporting instructions are available in [SECURITY.md](../SECURITY.md).
- [ ] Publish a software bill of materials or dependency inventory if the release process adopts one; do not claim one exists until it is generated and checked.

See the [Security Model](SECURITY.md) and the repository's [AI-assisted contribution policy](AI_ASSISTED_CONTRIBUTIONS.md).

## Gate 7 — Accessibility and usability

- [ ] Complete keyboard-only walkthroughs of login, launcher, panels, application switching, Settings and error/recovery flows.
- [ ] Test meaningful large-text and high-contrast configurations.
- [ ] Check focus order, focus restoration, accessible names, roles and state changes in supported GTK surfaces.
- [ ] Complete and record a manual Orca walkthrough on the installed release candidate. Record what was announced and any failures.
- [ ] Document the SCTK shell's accessibility boundary and avoid implying that GTK AT-SPI coverage also applies to SCTK.
- [ ] Check reduced-motion and other user preference behavior where the implementation claims support.

Automated AT-SPI results are useful evidence but are not a substitute for manual listening and keyboard interaction. See [Accessibility](ACCESSIBILITY.md) and [Shell accessibility testing](SHELL_ACCESSIBILITY_TESTING.md).

## Gate 8 — Documentation, migration and support

- [ ] Walk through the README preview instructions on a clean supported development environment.
- [ ] Walk through install, upgrade, removal and recovery instructions using the exact release artifacts.
- [ ] Review every user-facing page linked from the README and documentation index for stale versions, paths, options and unsupported claims.
- [ ] Verify Markdown heading order, descriptive links, image alternatives, code-fence labels and narrow table layouts.
- [ ] Run `python3 scripts/check-doc-links.py` and resolve broken local links.
- [ ] Publish a support matrix with tested versions and explicit exclusions.
- [ ] Prepare release notes that distinguish new behavior, fixes, known limitations and migration steps.

Historical qualification pages should remain tied to their original commits. Do not edit historical results to make them appear to qualify the release candidate.

## Gate 9 — Release artifacts and publication

- [ ] Produce source and binary artifacts from the pinned release commit.
- [ ] Generate SHA-256 checksums for every published artifact and verify them after upload.
- [ ] If signing is configured, sign the tag and artifacts and publish the verification instructions. Do not describe unsigned artifacts as signed.
- [ ] Confirm the release archive includes the correct licence, notices, documentation and source corresponding to the binaries.
- [ ] Test installation from the published release location, not only from a CI workspace.
- [ ] Publish the release notes, supported-platform statement, known limitations and recovery instructions alongside the artifacts.
- [ ] Verify the tag, release page, download links and checksums after publication.

The repository currently has no dedicated publishing/signing workflow in the inspected workflow directory. Decide whether publication remains a documented maintainer procedure or whether a separately reviewed workflow will be added. Do not imply automated signing or publication before that exists.

## Evidence record

For each required result, record:

| Field | Required value |
|---|---|
| Candidate | Full Git commit SHA and version string |
| Test | Exact command, workflow, job or manual procedure |
| Environment | Distribution, kernel, toolchain, hardware and relevant provider |
| Result | PASS, FAIL or NOT RUN |
| Evidence | Workflow URL, log, reviewed report or artifact reference |
| Operator | Person and date for manual or hardware observations |
| Limits | What the result does not establish |

Store only reviewed and appropriately redacted evidence. Do not publish serial numbers, credentials, private paths, input traces or user data.

## Release decision

A stable release is ready only when every in-scope gate is complete, unresolved failures are reviewed, exclusions are explicit, the exact candidate packages have been tested, and the maintainer approves the final support statement. A green CI badge, a merged pull request or a completed documentation task is not sufficient.

**Result of this documentation audit:** release preparation guidance has been added. The audit did not run CI, install RPMs, test physical hardware, perform a manual Orca walkthrough, produce release artifacts, update package versions or publish a tag. Those gates remain open.