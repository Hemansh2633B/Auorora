//! Names are stable Settings destinations, not programs or user-supplied commands.
pub const SECTIONS: &[(&str, &str)] = &[
    (
        "Appearance",
        "Personalize wallpaper, desktop colors, theme, font and icons",
    ),
    (
        "Keyboard",
        "Shortcuts, function keys, keybindings and input",
    ),
    ("Mouse", "Pointer, touchpad and input devices"),
    ("Windows", "Window layout, placement and focus"),
    ("Displays", "Outputs, monitors, scaling and resolution"),
    ("Audio", "Volume, speakers, microphone and sound"),
    ("Network", "Wi-Fi, wireless and wired connections"),
    ("Bluetooth", "Bluetooth adapters and paired devices"),
    ("Power", "Battery, charging and power profiles"),
    ("Session", "Desktop session and login preferences"),
    (
        "Startup Applications",
        "Autostart, login programs and background services",
    ),
    ("Notifications", "Notification preferences and alerts"),
    ("Privacy", "Clipboard and launcher history preferences"),
    ("About", "System information and service availability"),
    ("Panels", "Panel layout, docks, widgets and work area"),
];
pub fn matches(title: &str, description: &str, query: &str) -> bool {
    if query.len() > 256 {
        return false;
    }
    let text = format!("{title} {description}").to_lowercase();
    query
        .split_whitespace()
        .all(|w| text.contains(&w.to_lowercase()))
}
