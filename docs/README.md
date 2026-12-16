# Aurora documentation

This index separates day-to-day instructions from implementation notes and historical qualification records. Read the status note on each versioned document before using its commands or results.

> **Repository status:** the candidate workspace version is `1.0.0-rc.1`. These documents describe a development tree. They do not constitute a 1.0.1 release or certify a hardware configuration.

## Start here

- [First session: open Terminal with Super+D](USER_GUIDE.md)
- [Personalize wallpaper, colors, and desktop icons](PERSONALIZATION.md)
- [Project overview and nested preview](../README.md)
- [First run and Welcome](FIRST_RUN.md)
- [User guide — 0.9 integrated baseline](USER_GUIDE_0.9.md)
- [Application catalogue](APPLICATIONS.md)
- [Known limitations](KNOWN_LIMITATIONS.md)
- [Compatibility matrix](COMPATIBILITY_MATRIX.md)

The 0.9 user guide documents the integrated desktop baseline. Where behavior has changed since that milestone, prefer the implementation and current limitation notes over an old screenshot or command.

## Use Aurora

- [Desktop directory and ownership](DESKTOP_MANAGER.md)
- [Desktop icons and placement](DESKTOP_ICONS.md)
- [Context menus and input ownership](RIGHT_CLICK_AND_CONTEXT_MENUS.md)
- [Window management](WINDOW_MANAGEMENT.md)
- [Panels and panel editor](PANEL_SYSTEM.md)
- [Keyboard shortcuts](KEYBOARD_SHORTCUTS.md)
- [Input and touchpad](INPUT_AND_TOUCHPAD.md)
- [Laptop function keys](LAPTOP_FUNCTION_KEYS.md)
- [Files](FILES.md)
- [Terminal](TERMINAL.md)
- [System Monitor](SYSTEM_MONITOR.md)
- [Settings](SETTINGS.md)
- [Notifications](NOTIFICATIONS.md)
- [Clipboard](CLIPBOARD.md)

## Device controls and session integration

- [Audio](AUDIO.md)
- [Bluetooth](BLUETOOTH.md)
- [Network](NETWORK.md)
- [Power](POWER.md)
- [Autostart applications](AUTOSTART.md)
- [Keyboard backlight](KEYBOARD_BACKLIGHT.md)
- [Haptic feedback capability](HAPTIC_FEEDBACK.md)
- [Display outputs](OUTPUTS.md)

## Installation and recovery

- [Fedora build, install, upgrade and removal](FEDORA_INSTALLATION.md)
- [Nested session startup](SESSION_STARTUP.md)
- [Experimental native session](NATIVE_SESSION.md)
- [Session recovery](SESSION_RECOVERY.md)
- [Display recovery](DISPLAY_RECOVERY.md)
- [Dependencies and provider availability](DEPENDENCIES.md)

Native-session instructions are for controlled testing. Keep a working fallback login and follow the recovery procedure before acquiring a physical seat.

## Architecture and compatibility

- [Architecture and process boundaries](ARCHITECTURE.md)
- [Wayland, KDE and freedesktop compatibility](COMPATIBILITY_ARCHITECTURE.md)
- [Compatibility matrix](COMPATIBILITY_MATRIX.md)
- [Compatibility testing](COMPATIBILITY_TESTING.md)
- [XWayland compatibility](XWAYLAND_COMPATIBILITY.md)
- [D-Bus API compatibility](DBUS_API_COMPATIBILITY.md)
- [Session and system services](DBUS_ARCHITECTURE.md)
- [Portal boundaries](PORTALS.md)
- [Portal security](PORTAL_SECURITY.md)
- [Window manager](WINDOW_MANAGER_0.9.md)
- [Layer-shell policy](LAYER_SHELL.md)
- [Architecture decision records](DECISIONS.md)

## Security, privacy and accessibility

- [Security model](SECURITY.md)
- [Accessibility scope](ACCESSIBILITY.md)
- [Manual shell accessibility worksheet](SHELL_ACCESSIBILITY_TESTING.md)
- [Hardware validation procedure](HARDWARE_VALIDATION.md)
- [Performance budgets and measurements](PERFORMANCE.md)

Automated accessibility and hardware fixtures are not substitutes for manual Orca testing, keyboard-only observation or physical-device validation. Record unperformed checks as **NOT RUN**.

## Desktop feature compatibility and visual identity

- [Plasma feature inventory](PLASMA_FEATURE_PARITY.md)
- [Plasma compatibility architecture](PLASMA_PARITY_ARCHITECTURE.md)
- [Plasma parity roadmap](PLASMA_PARITY_ROADMAP.md)
- [Desktop reference map](PLASMA_DESKTOP_REFERENCE.md)
- [Panel widget API](WIDGET_API.md)
- [Application icons and themes](APP_ICONS_AND_THEMES.md)
- [Pixel World visual identity](BRAND_IDENTITY.md)

## Development and contribution

- [Development environment and verification](DEVELOPMENT.md)
- [Contributing to Aurora](../CONTRIBUTING.md)
- [AI-assisted contribution rules](AI_ASSISTED_CONTRIBUTIONS.md)
- [Documentation quality and Markdown accessibility policy](DOCUMENTATION_POLICY.md)
- [Rust service architecture](RUST_SERVICE_ARCHITECTURE.md)
- [GTK4 design system](GTK4_DESIGN_SYSTEM.md)
- [Application testing](APPLICATION_TESTING.md)
- [Fault injection](FAULT_INJECTION.md)

## Release preparation and qualification

- [Aurora 1.0.1 stable-release preparation](RELEASE_1.0.1.md) — current release decision record and checklist.
- [Road to 1.0](ROAD_TO_1.0.md) — proposed support scope and sixteen qualification gates.
- [Current implementation status](IMPLEMENTATION_STATUS.md) — implementation versus test and operator evidence.
- [0.10 development qualification](QUALIFICATION_0.10.md) — historical development ledger, not a stable-release sign-off.
- [Historical release checklists](RELEASE_CHECKLIST.md) — retained milestone records; not the 1.0.1 release authority.

A release claim must identify the exact commit, package set, workflow runs and operator evidence. Never transfer a pass from one revision or test environment to another.

## Historical records

The following documents preserve earlier designs, experiments and test evidence. They are useful for tracing decisions, but their version numbers, package assumptions and results apply only to their recorded revisions.

- [0.8 architecture](ARCHITECTURE_0.8.md)
- [0.8 qualification](QUALIFICATION_0.8.md)
- [0.5 source audit](0.5_SOURCE_AUDIT.md)
- [0.5 qualification](QUALIFICATION_0.5.md)
- [0.9 qualification](QUALIFICATION_0.9.md)
- [0.9 documentation audit](DOCUMENTATION_AUDIT_0.9.md)
- [0.9 usability audit](USABILITY_AUDIT_0.9.md)
- [Reliability audit](RELIABILITY_AUDIT.md)
- [Rust migration audit](RUST_MIGRATION_AUDIT.md)
- [Migration test results](MIGRATION_TEST_RESULTS.md)
- [Earlier application architecture](APPLICATION_ARCHITECTURE.md)

Historical pages are not deleted solely because they are old. Their status and scope must remain clear, and current instructions must not silently depend on obsolete procedures.