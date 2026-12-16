# Aurora 1.0.1 release handoff

**Publication status: hold.** The source tree identifies itself as `1.0.0-rc.1` (Fedora RPM `1.0.0~rc.1`). There is no stable 1.0.1 artifact identified by this document. Use the notes below to prepare the release announcement; publish it only after the final version, supported configurations, and artifact checksums have been confirmed.

## Draft notes for users

- **Personalize the desktop.** In **Settings → Appearance**, choose a landscape, preview a local photo, or set a solid background. Save the default profile to apply wallpaper and palette changes in either shell without logging out. GTK users can also resize desktop file icons or hide them without deleting files. See [Personalization](PERSONALIZATION.md).
- **Find your terminal.** Press **Super+D**, type **Aurora Terminal**, and press **Enter**. The checkout supervisors register it in their session, and the Fedora login package requires it. On a base-only installation, Terminal is a separate package. See [Terminal troubleshooting](TERMINAL.md#if-terminal-is-missing-from-superd).
- **Arrange your workspace.** Add **Peek at desktop** to a panel or press **Super+Ctrl+D** to reveal the desktop without minimizing applications. Press it again to return. Pager labels and wheel navigation can be configured per panel. See [Configure panels](PANEL_SYSTEM.md).

**Installing or upgrading:** Follow the [Fedora instructions](FEDORA_INSTALLATION.md) for the suite or a standalone application. Use packages from one build. Keep a pre-upgrade copy of your profile: an older Aurora binary may reject newer keys. Upgrading packages does not restart a running compositor. Keep another working login available if trying the experimental native session.

**Limits to include in the announcement:** State exactly which hardware and application configurations were tested. Do not imply universal DRM, multi-GPU, suspend, or screen-reader support. Aurora does not supply a screen locker. GTK and SCTK have different [accessibility capabilities](ACCESSIBILITY.md); the [limitations register](KNOWN_LIMITATIONS.md) lists other exclusions.

## Maintainer checklist

Use one final commit and the RPMs built from it throughout. If a release fix changes the commit, update the evidence record and repeat the affected checks. The [full qualification criteria](ROAD_TO_1.0.md) define the acceptance standard; this is the order in which to collect and publish the results.

1. **Settle the release identity.** A release candidate named `1.0.0-rc.1` is not a `1.0.0` stable release. Link the canonical 1.0.0 release if one exists. If the project intentionally skips it, record the maintainer’s decision in the changelog. Align Cargo, the lockfile, RPM version, and final changelog heading on the approved version. Run `python3 scripts/release-version.py` and `python3 scripts/release-version.py --rpm`; for a 1.0.1 stable build both must print `1.0.1`.
2. **Build and install the exact artifacts.** Record the full commit SHA and links to the Rust, native, desktop-service, application, and Fedora jobs. Review skipped and failed jobs. Verify the [RPM manifest](FEDORA_INSTALLATION.md#verify-a-ci-candidate). Exercise clean installation, standalone apps, the session and suite, upgrade with an existing profile, interrupted-transaction recovery, and removal without changing the default login. Identify the upgrade baseline by version and revision; a development predecessor is not a tested stable upgrade path.
3. **Exercise the installed desktop.** With both shells, open Terminal through **Super+D**, run `pwd`, and switch away and back. In a disposable profile verify a user `Hidden=true` mask still hides the entry. Change a wallpaper and panel, save, sign in again, and recover a backup. Exercise Files, third-party clients and portals, including permission denial, cancellation, and document grant revocation. Review startup, idle, resource growth, and cleanup against the [performance procedures](PERFORMANCE.md).
4. **Record the human checks.** On each claimed hardware configuration, verify login, first frame, input and output reconnect, display rollback, VT switching, suspend/resume, and return to a working login. Use the [hardware worksheet](HARDWARE_VALIDATION.md). On the same package set, record separate keyboard-only, large-text, high-contrast, and Orca observations using the [accessibility worksheet](SHELL_ACCESSIBILITY_TESTING.md). AT-SPI inspection is not a listening test.
5. **Review what will be distributed.** Inspect permissions, session startup, changed dependencies, third-party notices, source archive, and artwork. Confirm AI disclosures and human review for included contributions. Walk through the public install and recovery instructions. Resolve in-scope failures rather than silently dropping them from the support statement.
6. **Publish after approval.** Record who approved the supported scope and residual limitations. Tag the verified commit, publish the matching source, RPM identities, checksums and verification instructions, and check the downloads from the release page. Describe signatures only if they were created and verified. Do not relabel unsigned CI packages as signed stable artifacts.

## Evidence required for sign-off

Record each procedure as **PASS**, **FAIL**, or **NOT RUN**, together with its exact commit, package identity, environment, command or manual steps, expected and observed result, and evidence link. For physical and accessibility checks, include the operator and date. Redact private paths, terminal contents, device serial numbers, and credentials.

A maintainer can approve publication once this record identifies the final artifacts, supported scope, and disposition of every in-scope gate. Until then, direct users to the [candidate installation guide](FEDORA_INSTALLATION.md), not a stable download.
