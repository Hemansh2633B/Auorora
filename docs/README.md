# Aurora documentation

**Version: 1.0.0-rc.1.** Start with a windowed preview if you have not used Aurora before. The Fedora login session remains experimental; the [release checklist](RELEASE_CHECKLIST.md) distinguishes planned checks from verified results.

## Start here

| I want to… | Guide |
|---|---|
| Try Aurora without changing my login | [Start the GTK preview](../README.md#try-the-gtk-desktop-without-changing-your-login) |
| Open an app and learn the default shortcuts | [Your first session](USER_GUIDE.md) |
| Find Terminal in Super+D | [Open or troubleshoot Aurora Terminal](TERMINAL.md) |
| Change my wallpaper, colors, or desktop icons | [Personalize the desktop](PERSONALIZATION.md) |
| Add a dock or arrange panel widgets | [Configure panels](PANEL_SYSTEM.md) |
| Install the desktop suite or a single app | [Fedora 44 installation](FEDORA_INSTALLATION.md) |
| Evaluate the candidate for release | [Release checklist](RELEASE_CHECKLIST.md) and [support gates](ROAD_TO_1.0.md) |

## Everyday desktop use

- [Desktop directory and ownership](DESKTOP_MANAGER.md)
- [Working with desktop icons](DESKTOP_ICONS.md)
- [Context menus and input ownership](RIGHT_CLICK_AND_CONTEXT_MENUS.md)

## Applications

- [Installed applications and helpers](APPLICATIONS.md)
- [Aurora Files](FILES.md)
- [Aurora Terminal](TERMINAL.md)
- [Aurora System Monitor](SYSTEM_MONITOR.md)
- [Profile settings](SETTINGS.md)
- [Notifications](NOTIFICATIONS.md)
- [Wayland data transfer](CLIPBOARD.md)
- [Launcher registration and artwork](APP_ICONS_AND_THEMES.md)
- [Aurora visual identity — Pixel World](BRAND_IDENTITY.md)

## Shell and window management

- [Window placement and recovery](WINDOW_MANAGER_0.9.md)
- [Desktop shell and launcher](DESKTOP_SHELL.md)
- [GTK shell (optional)](GTK4_SHELL.md)
- [Managing windows in Aurora](WINDOW_MANAGEMENT.md)
- [Outputs on a nested canvas](OUTPUTS.md)

## Keyboard and laptop input

- [Laptop function row: what Aurora can control](LAPTOP_FUNCTION_KEYS.md)
- [Function keys and shortcuts](KEYBOARD_SHORTCUTS.md)
- [Diagnose a function-row key without recording typing](INPUT_DIAGNOSTICS.md)
- [Native input](INPUT_AND_TOUCHPAD.md)
- [Keyboard illumination](KEYBOARD_BACKLIGHT.md)
- [Haptic feedback](HAPTIC_FEEDBACK.md)

## Device controls and services

- [Dependencies and provider availability](DEPENDENCIES.md)
- [Audio control](AUDIO.md)
- [Bluetooth](BLUETOOTH.md)
- [Network](NETWORK.md)
- [Power](POWER.md)
- [File access in an Aurora login](PORTALS.md)
- [Rootless X11 compatibility (opt in)](XWAYLAND.md)

## Installation and recovery

- [Experimental login on Fedora](NATIVE_SESSION.md)
- [Recovery boundaries](SESSION_RECOVERY.md)
- [Start a nested desktop](SESSION_STARTUP.md)
- [Display preview recovery](DISPLAY_RECOVERY.md)

## Development

- [Develop and test Aurora 0.9](DEVELOPMENT.md)
- [Documentation is part of the change](DOCUMENTATION_POLICY.md)
- [Roadmap after the 0.9 integration](ROADMAP.md)
- [Aurora 0.9 implementation status](IMPLEMENTATION_STATUS.md)

## Design and interoperability

- [Plasma capability inventory](PLASMA_FEATURE_PARITY.md), [upstream reference map](PLASMA_DESKTOP_REFERENCE.md), and [parity roadmap](PLASMA_PARITY_ROADMAP.md)
- [Linux/KDE compatibility matrix](COMPATIBILITY_MATRIX.md) and [compatibility lab](COMPATIBILITY_TESTING.md)
- [Panel widget contract](WIDGET_API.md)

## Architecture and internals

- [Aurora 0.9 architecture](ARCHITECTURE.md)
- [KMS card owner: implementation and limits](KMS_CARD_OWNER_DESIGN.md)
- [Display proposals and the atomicity boundary](MULTI_OUTPUT_TRANSACTIONS.md)
- [Native seat and device lifetimes](SESSION_LIFECYCLE.md)
- [Layer-shell policy](LAYER_SHELL.md)
- [Native backend (experimental)](NATIVE_BACKEND.md)
- [Bus compatibility contract](DBUS_API_COMPATIBILITY.md)
- [Session and system services](DBUS_ARCHITECTURE.md)
- [GTK4 client conventions](GTK4_DESIGN_SYSTEM.md)
- [Aurora Architecture Decision Records](DECISIONS.md)

## Security and permissions

- [Aurora Security Model](SECURITY.md)
- [Portal authority and proposed capture design](PORTAL_SECURITY.md)
- [Production interpreter policy](PYTHON_RUNTIME_POLICY.md)

## Testing and qualification

- [Historical 0.10 reliability ledger](QUALIFICATION_0.10.md)
- [Road to 1.0: support scope and gates](ROAD_TO_1.0.md)

- [0.9 development qualification — not signed off](QUALIFICATION_0.9.md)
- [Release readiness checklist](RELEASE_CHECKLIST.md)
- [0.9 documentation audit](DOCUMENTATION_AUDIT_0.9.md)
- [Aurora 0.9 limitations](KNOWN_LIMITATIONS.md)
- [Hardware validation record](HARDWARE_VALIDATION.md)
- [Accessibility scope](ACCESSIBILITY.md)
- [Desktop accessibility qualification](SHELL_ACCESSIBILITY_TESTING.md)
- [Application acceptance and reproduction](APPLICATION_TESTING.md)
- [Testing the nested compositor (0.0.4)](COMPOSITOR_TESTING.md)
- [Fault tests and evidence scope](FAULT_INJECTION.md)
- [Aurora Performance Budgets and Benchmarking](PERFORMANCE.md)
- [What the rootless X11 path actually tests](XWAYLAND_COMPATIBILITY.md)

## Earlier milestones

Historical baselines, proposals and test results below describe their original revision. For current install and login instructions, use [Fedora installation](FEDORA_INSTALLATION.md) and [Your first session](USER_GUIDE.md).

- [0.8 development architecture](ARCHITECTURE_0.8.md)
- [0.8 development qualification](QUALIFICATION_0.8.md)
- [0.5.0 qualification ledger — draft, not a release sign-off](QUALIFICATION_0.5.md)
- [Desktop applications (0.4 development)](APPLICATION_ARCHITECTURE.md)
- [Aurora 0.3.3 qualification matrix — development, not release sign-off](MIGRATION_TEST_RESULTS.md)
- [0.3.1 development compatibility matrix](COMPATIBILITY_MATRIX.md)
- [Aurora Compatibility and Platform Support](COMPATIBILITY.md)
- [0.3.3 process boundaries](RUST_SERVICE_ARCHITECTURE.md)
- [0.3.1 reliability audit (development)](RELIABILITY_AUDIT.md)
- [0.3.3 installed-path audit](RUST_MIGRATION_AUDIT.md)
- [0.5 intake: ownership and failure boundaries](0.5_SOURCE_AUDIT.md)
- [Everyday desktop audit — merged 0.8 baseline](USABILITY_AUDIT_0.9.md)
