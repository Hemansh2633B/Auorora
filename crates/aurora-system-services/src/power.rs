use super::*;
pub(super) fn snapshot(root: Props, battery: Props) -> View {
    let mut v = View::default();
    if let Some(b) = prop::<bool>(&root, "OnBattery") {
        v.label(if b { "On battery" } else { "External power" })
    }
    if prop::<bool>(&root, "LidIsPresent") == Some(true) {
        if let Some(closed) = prop::<bool>(&root, "LidIsClosed") {
            v.label(if closed { "Lid closed" } else { "Lid open" })
        }
    }
    if prop::<bool>(&battery, "IsPresent") != Some(true) {
        v.label("No battery reported");
        return v;
    }
    let state = prop::<u32>(&battery, "State");
    v.label(match state {
        Some(1) => "Charging",
        Some(2) => "Discharging",
        Some(3) => "Empty",
        Some(4) => "Fully charged",
        _ => "Status unknown",
    });
    if let Some(n) = prop::<f64>(&battery, "Percentage").filter(|n| (0.0..=100.0).contains(n)) {
        v.battery = Some((n.round_ties_even() as u8, state == Some(1)));
        v.label(format!("{n:.0}%"))
    }
    if matches!(state, Some(1 | 2)) {
        if let Some(s) = prop::<i64>(
            &battery,
            if state == Some(1) {
                "TimeToFull"
            } else {
                "TimeToEmpty"
            },
        )
        .filter(|s| *s > 0)
        {
            v.label(format!("Provider estimate: {} min", s / 60))
        }
    }
    v
}
