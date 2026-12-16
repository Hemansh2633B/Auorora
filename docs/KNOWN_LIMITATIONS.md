# Aurora 0.9 limitations

A missing provider is different from a missing implementation. An implemented and tested software path can still be unqualified on a physical machine.

| Area | Boundary and likely symptom | Safe response / evidence |
|---|---|---|
| Native KMS | **Implementation:** one atomic card, GLES composition, linear XRGB8888 primary buffers. Not legacy KMS, direct scanout, HDR or VRR. Allocation or TEST_ONLY can reject an arrangement. | Try nested mode; retain your working desktop. [Card owner](KMS_CARD_OWNER_DESIGN.md) |
| Multiple outputs | **Hardware validation:** nested heads verify logical geometry, not synchronized physical pixels. A vanished connector cannot be restored; clients may migrate or park. | Don't Keep an unreadable preview. Use a fallback VT. [Display recovery](DISPLAY_RECOVERY.md) |
| Driver support | **Validation:** no general GPU/driver compatibility or bounded driver-call latency claim. A successful atomic request is not readable scanout. | Record kernel, driver, connectors, timings and visible results on the [hardware sheet](HARDWARE_VALIDATION.md). |
| Login and recovery | **Validation:** descriptor install is tested separately from GDM login, VT recovery and suspend. A compositor crash disconnects clients; unsaved work is not recovered. | Keep another selectable session; [recover/remove the entry](NATIVE_SESSION.md). |
| Laptop/Fn | **Firmware/provider:** an engraved key may emit a different symbol or none. No generic Fn-lock state/setter or camera shutter control. | Check firmware documentation and use the [focused probe](INPUT_DIAGNOSTICS.md); disable duplicate handling. |
| Touchpad | **Implementation/provider:** one configurable pad for toggle; hardware modes and ambiguous devices are not software switches. Haptics **NOT AVAILABLE**. | Use supported libinput preferences, or leave the binding unset. [Touchpad](INPUT_AND_TOUCHPAD.md) |
| Accessibility | **Implementation/validation:** SCTK has no AT-SPI widget tree. Seeing GTK nodes or pixels doesn't establish spoken names, reading order or physical keyboard usability. | Try GTK; use the [manual Orca worksheet](SHELL_ACCESSIBILITY_TESTING.md). |
| Applications | **Implementation:** bounded local file operations, not a backup or network file manager. XWayland opt-in is not universal X11 compatibility. | Use appropriate external applications; consult [catalogue](APPLICATIONS.md) and [X11 matrix](XWAYLAND_COMPATIBILITY.md). |
| Portals and isolation | **Implementation:** limited FileChooser/Settings backend; no Aurora screencast/remote desktop portal. Same-UID unconfined clients aren't mutually sandboxed. | Use an existing qualified desktop for unsupported portals. [Portal security](PORTAL_SECURITY.md) |
| Service controls | **Provider:** absent light device, mixer endpoint, D-Bus owner, real locker or policy authorization can make actions unavailable. | Inspect capabilities/readback. Don't write sysfs or relax permissions. [Dependencies](DEPENDENCIES.md) |
| Performance and energy | **Validation:** nested CPU/PSS/interaction samples measure a particular workload, not battery life, power or input-to-photon latency. | Compare matched hardware/workloads; see [performance evidence](PERFORMANCE.md). |
| Packaging | **Distribution:** experimental Fedora RPMs, not a Fedora distribution, signed production channel or replacement display manager. | Verify build origin/version; install apps alone or use nested preview. [Fedora installation](FEDORA_INSTALLATION.md) |
