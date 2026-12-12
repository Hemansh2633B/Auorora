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

/// Offer only profiles actually advertised by this owner. The provider, not
/// Settings, decides authorization and whether hardware can apply a request.
pub(super) fn profiles(props: Props) -> View {
    let mut view = View::default();
    let active = prop::<String>(&props, "ActiveProfile");
    view.label(format!(
        "Power profile: {}",
        active
            .as_deref()
            .map(clean)
            .unwrap_or_else(|| "unknown".into())
    ));
    for row in prop::<Vec<Props>>(&props, "Profiles")
        .unwrap_or_default()
        .into_iter()
        .take(16)
    {
        if let Some(id) = prop::<String>(&row, "Profile") {
            if matches!(id.as_str(), "balanced" | "power-saver" | "performance")
                && active.as_ref() != Some(&id)
            {
                view.action(
                    format!("Use {id}"),
                    PPD_PATH,
                    PROPS,
                    "Set",
                    Some((PPD, "ActiveProfile", id.to_variant()).to_variant()),
                );
            }
        }
    }
    view
}

#[cfg(test)]
mod profile_tests {
    use super::*;

    #[test]
    fn only_offered_alternatives_become_actions() {
        let profiles: Vec<Props> = ["balanced", "power-saver", "unexpected"]
            .into_iter()
            .map(|s| Props::from([("Profile".into(), s.to_variant())]))
            .collect();
        let v = profiles_view(profiles);
        assert_eq!(v.commands.len(), 1);
        assert_eq!(v.commands[0].label, "Use power-saver");
        assert_eq!(v.commands[0].path, PPD_PATH);
        assert_eq!(v.commands[0].method, "Set");
    }
    fn profiles_view(rows: Vec<Props>) -> View {
        profiles(Props::from([
            ("ActiveProfile".into(), "balanced".to_variant()),
            ("Profiles".into(), rows.to_variant()),
        ]))
    }
}
