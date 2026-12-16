# Security policy

Aurora is a Linux desktop environment and compositor. Security reports may involve session isolation, Wayland clients, portals, file handling, process control, device access or system-service integration.

## Reporting a vulnerability

Please do not publish exploitable details, credentials, private user data or reproduction material for an unpatched vulnerability in a public issue.

Use the repository's **Security** tab and GitHub's **Report a vulnerability** / private vulnerability reporting feature when it is available. If private reporting is not enabled for this repository, contact the maintainer through the GitHub profile rather than posting sensitive details publicly.

Include the affected commit or release, the component and configuration, impact, and a minimal reproduction where it is safe to provide one. Redact credentials, personal data, device serials and private paths. Do not attach user files or logs that contain clipboard contents, keystrokes or private documents.

## Supported versions

There is no stable 1.0.x release published in the repository metadata reviewed for this policy. Until a stable support window is published, report security issues against the current default branch and identify the exact commit. Do not assume a development build is maintained as a production release.

## Security expectations for contributors

- Do not run the compositor or user-facing desktop processes as root.
- Use system authorization mechanisms for privileged operations.
- Validate IPC identity, schemas, bounds, cancellation and owner lifetime.
- Treat paths, desktop entries, titles, configuration and client metadata as untrusted input.
- Keep secrets and private user content out of logs and test fixtures.
- Disclose AI-generated or materially AI-modified code and review it as required by the [AI-assisted contribution policy](docs/AI_ASSISTED_CONTRIBUTIONS.md).

See the detailed [Aurora Security Model](docs/SECURITY.md).