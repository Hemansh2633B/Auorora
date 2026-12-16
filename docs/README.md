# Aurora documentation

**New to Aurora?** Start with the [nested preview](../README.md#try-the-gtk-desktop-without-changing-your-login). It runs inside a host window; it does not require switching display managers or granting access to `/dev/dri`. For an installed system, start with [Fedora installation](FEDORA_INSTALLATION.md).

## Use the 0.9 desktop

| I want to… | Read |
|---|---|
| Choose a shell or get back to a working login | [First run](FIRST_RUN.md) · [Native session and recovery](NATIVE_SESSION.md) |
| Find an app, use the panel or recover a minimized window | [User guide](USER_GUIDE_0.9.md) · [Window and workspace shortcuts](WINDOW_MANAGER_0.9.md) |
| Choose where desktop files live, copy files or arrange icons | [Directory selection and safety](DESKTOP_MANAGER.md) · [Desktop icons](DESKTOP_ICONS.md) · [Files](FILES.md) |
| Use menus without a mouse or configure launcher favorites | [Context menus](RIGHT_CLICK_AND_CONTEXT_MENUS.md) · [App discovery and themes](APP_ICONS_AND_THEMES.md) |
| Use the terminal or inspect a process | [Terminal](TERMINAL.md) · [System Monitor](SYSTEM_MONITOR.md) |
| Configure touchpad gestures or keyboard lighting | [Input and touchpad](INPUT_AND_TOUCHPAD.md) · [Backlight and lock indicators](KEYBOARD_BACKLIGHT.md) · [Haptic availability](HAPTIC_FEEDBACK.md) |

## Build, test and diagnose

- [Development](DEVELOPMENT.md) and [Fedora builds](FEDORA_INSTALLATION.md#build): prerequisites and commands. [Architecture](ARCHITECTURE.md) and [display transactions](MULTI_OUTPUT_TRANSACTIONS.md): which process owns which operation.
- [Usability audit](USABILITY_AUDIT_0.9.md): what was usable at the **start** of 0.9. [Qualification](QUALIFICATION_0.9.md): what has actually been exercised, by revision. Neither is a promise of hardware support.
- [Compositor tests](COMPOSITOR_TESTING.md), [application tests](APPLICATION_TESTING.md) and [shell accessibility tests](SHELL_ACCESSIBILITY_TESTING.md): automated fixtures and their limits. Use [hardware validation](HARDWARE_VALIDATION.md) for physical-seat testing.
- [Security](SECURITY.md) and [runtime interpreter policy](PYTHON_RUNTIME_POLICY.md): permissions, service boundaries and installed-package checks.

## Earlier milestones

| Milestone | Record |
|---|---|
| 0.8 | [Single-card native architecture](ARCHITECTURE_0.8.md) and [qualification](QUALIFICATION_0.8.md) |
| 0.5 | [GTK shell](GTK4_SHELL.md) and [qualification](QUALIFICATION_0.5.md) |
| 0.4 | [Native application architecture](APPLICATION_ARCHITECTURE.md) |
| 0.3 | [Service migration and test results](MIGRATION_TEST_RESULTS.md) |

Older documents describe the packages and defaults of their respective builds. In particular, the base RPM's **staged** session descriptor and the 0.9 **selectable** session split are not the same installation.
