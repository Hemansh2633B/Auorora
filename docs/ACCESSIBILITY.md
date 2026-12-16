# Accessibility scope

Suite applications use GTK header bars, ordinary labelled controls, window actions and toolkit scaling. Files exposes entries as selectable children, Terminal provides VTE text selection and keyboard accelerators, and monitor metrics have a text alternative to graphs. The SHM panel task summary is not an accessible window list. Keyboard-only, high-contrast and screen-reader qualification must be reported separately.

In the launcher, type to filter, use arrows, Home/End or Page Up/Down (five rows), Return/keypad Enter to launch, Escape to dismiss. The current row has both a background and an edge marker. The existing nested test drives keyboard navigation and observes activation of the selected fixture. The custom SHM shell has no AT-SPI object tree; do not infer screen-reader support from keyboard navigation.

GTK Settings binds visible field labels to widgets and names editable controls. The display editor names connector/mode/scale/position controls; its Preview/Keep/Revert have mnemonics. The notification dismiss icon has an accessible name and tooltip. Toasts do not request keyboard focus. GTK high-contrast styling is not replaced with Aurora's palette. Public chooser tests locate visible widgets via AT-SPI, and the Settings test inspects an editable shortcut field's accessibility object. These are **not** a full Orca, large text, high contrast, multilingual or reduced-motion qualification.

`@` in the keyboard launcher searches running windows by title or app id. Up/Down and Return select a live window; Escape returns without launching anything. Files' **Ctrl+L** and **Ctrl+F** focus its location and filter; Monitor's **Ctrl+F** filters immutable samples even while paused. Monitor chart series differ by dash pattern as well as hue. Shared destructive dialogs default to Cancel.

## 0.5 development

The [GTK panel and chooser](GTK4_SHELL.md) are staged; the [AT-SPI contract and manual Orca worksheet](SHELL_ACCESSIBILITY_TESTING.md) specify separate automated, keyboard-only and listening gates.

The GTK panel window name includes the connector, e.g. “Aurora panel · aurora-1”. Applications remains the first named interactive control. Automated tests match live shell PID, showing state, output name and keyboard focus rather than counting stale windows after a restart. [Automated versus human qualification](QUALIFICATION_0.5.md).

## 0.9 checks

Use **Super+F10**, then Tab to visit panel controls, and Escape to leave panel-focus mode. After dismissing a desktop menu, activate a window and confirm keystrokes go to that window. Compare the [automated GTK results](QUALIFICATION_0.9.md) with the [manual Orca worksheet](SHELL_ACCESSIBILITY_TESTING.md); leave listening results NOT RUN until observed.

For the 0.10 overview, launch two distinct applications, switch to an empty workspace, open **Show all workspaces** in the GTK launcher and navigate with Home/Up/Down. Confirm that the row announces workspace, output, active/minimized state and title, and that Return restores input to the chosen app. Repeat after closing one listed window, with large text and HighContrast. Check Escape and the row context menu by keyboard. Record **what Orca actually spoke**, including failures; the [AT-SPI test](../tests/apps/shell_review.py) observes roles, focus and a real PTY effect, not speech. Manual Orca: NOT RUN.
