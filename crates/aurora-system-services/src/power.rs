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

// Query the unique owner without authorization or side effects. Only the later
// confirmed invocation may prompt. Old-owner callbacks are cancelled by Endpoint.
pub(super) fn session_actions(s: Rc<State>, ep: Endpoint, mut view: View, index: usize) {
    let actions = [
        ("Suspend", "Suspend", "CanSuspend"),
        ("Restart", "Reboot", "CanReboot"),
        ("Shut down", "PowerOff", "CanPowerOff"),
    ];
    let Some(&(title, method, query)) = actions.get(index) else {
        s.finish(Ok(view));
        return;
    };
    let next = ep.clone();
    ep.call(LOGIN_PATH, MANAGER, query, None, false, move |r| {
        if r.ok()
            .and_then(|v| v.get::<(String,)>())
            .is_some_and(|(v,)| matches!(v.as_str(), "yes" | "challenge"))
        {
            view.commands.push(Command {
                label: title.into(),
                confirmation: Some("This affects your running session.".into()),
                path: LOGIN_PATH.into(),
                iface: MANAGER,
                method,
                params: Some((true,).to_variant()),
            });
        }
        session_actions(s, next, view, index + 1);
    });
}
pub(super) const KBD: &str = "org.freedesktop.UPower.KbdBacklight";
pub(super) const KBD_PATH: &str = "/org/freedesktop/UPower/KbdBacklight";
fn light_view(max: i32, level: i32) -> View {
    let mut v = View::default();
    if max < 1 || !(0..=max).contains(&level) {
        v.label("Keyboard backlight: NOT AVAILABLE");
        return v;
    }
    v.keyboard_light = Some(KeyboardLight { max, level });
    v.label(format!("Keyboard backlight: {level} of {max}"));
    let mut seen = Vec::new();
    for (label, n) in [
        ("Turn backlight off", 0),
        ("Dimmer", level.saturating_sub(1)),
        ("Half brightness", max / 2),
        ("Brighter", level.saturating_add(1)),
        ("Full brightness", max),
    ] {
        if n != level && (0..=max).contains(&n) && !seen.contains(&n) {
            seen.push(n);
            v.action(
                label,
                KBD_PATH,
                KBD,
                "SetBrightness",
                Some((n,).to_variant()),
            );
        }
    }
    v
}
pub(super) fn keyboard(s: Rc<State>, ep: Endpoint) {
    let next = ep.clone();
    ep.call(KBD_PATH, KBD, "GetMaxBrightness", None, false, move |r| {
        let r = match r {
            Ok(v) => v,
            Err(e) => {
                s.finish(Err(e));
                return;
            }
        };
        let Some((max,)) = r.get::<(i32,)>().filter(|(m,)| *m > 0) else {
            s.finish(Ok(light_view(0, 0)));
            return;
        };
        next.call(KBD_PATH, KBD, "GetBrightness", None, false, move |r| {
            s.finish(
                r.and_then(|v| {
                    v.get::<(i32,)>()
                        .ok_or_else(|| "Invalid keyboard light readback".into())
                })
                .map(|(level,)| light_view(max, level)),
            )
        });
    });
}
#[cfg(test)]
mod light_tests {
    use super::*;
    #[test]
    fn never_offer_phantom_levels() {
        assert!(light_view(0, 0).commands.is_empty());
        assert!(light_view(2, 3).commands.is_empty());
        let view = light_view(1, 0);
        let light = view.keyboard_light.unwrap();
        assert!(light.set(-1).is_none() && light.set(0).is_none() && light.set(2).is_none());
        assert_eq!(view.commands.len(), 1);
        assert_eq!(
            view.commands[0].params.as_ref().unwrap().get::<(i32,)>(),
            Some((1,))
        );
    }
}
