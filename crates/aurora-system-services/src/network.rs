use super::*;
pub(super) fn snapshot(objects: Objects) -> View {
    let mut v = View::default();
    let root = objects
        .iter()
        .find(|(p, _)| p.as_str() == NET)
        .and_then(|(_, i)| i.get(NM));
    v.network_state = root
        .and_then(|p| prop::<u32>(p, "State"))
        .filter(|n| matches!(n, 10 | 20 | 30 | 40 | 50 | 60 | 70))
        .map(|n| n as u8);
    let wireless = root.and_then(|p| prop::<bool>(p, "WirelessEnabled"));
    v.label(match root.and_then(|p| prop::<u32>(p, "State")) {
        Some(10) => "Asleep",
        Some(20) => "Disconnected",
        Some(30) => "Disconnecting",
        Some(40) => "Connecting",
        Some(50) => "Local connection",
        Some(60) => "Site connection",
        Some(70) => "Connected",
        _ => "Unknown",
    });
    if let Some(on) = wireless {
        v.action(
            if on { "Disable Wi-Fi" } else { "Enable Wi-Fi" },
            NET,
            PROPS,
            "Set",
            Some((NM, "WirelessEnabled", (!on).to_variant()).to_variant()),
        );
    }
    let mut devices = 0;
    for (path, ifaces) in objects.iter().take(512) {
        let Some(dev) = ifaces.get("org.freedesktop.NetworkManager.Device") else {
            continue;
        };
        let kind = prop::<u32>(dev, "DeviceType");
        if !matches!(kind, Some(1 | 2)) {
            continue;
        }
        devices += 1;
        let state = prop::<u32>(dev, "State");
        let status = match state {
            Some(10) => "Unmanaged",
            Some(20) => "Unavailable",
            Some(30) => "Disconnected",
            Some(100) => "Active",
            Some(110) => "Disconnecting",
            Some(120) => "Failed",
            Some(40 | 50 | 60 | 70 | 80 | 90) => "Connecting",
            _ => "Unknown",
        };
        v.label(format!(
            "{} · {status}",
            if kind == Some(1) { "Wired" } else { "Wi-Fi" }
        ));
        if state == Some(100) {
            v.action(
                "Disconnect",
                path,
                "org.freedesktop.NetworkManager.Device",
                "Disconnect",
                None,
            )
        } else if kind == Some(1)
            && prop::<Vec<ObjectPath>>(dev, "AvailableConnections").is_some_and(|p| !p.is_empty())
        {
            let slash = ObjectPath::try_from("/").expect("constant path");
            v.action(
                "Connect wired network",
                NET,
                NM,
                "ActivateConnection",
                Some((&slash, path, &slash).to_variant()),
            )
        }
        if kind == Some(2) && wireless == Some(true) {
            v.action(
                "Scan",
                path,
                "org.freedesktop.NetworkManager.Device.Wireless",
                "RequestScan",
                Some((Props::new(),).to_variant()),
            );
            if let Some(w) = ifaces.get("org.freedesktop.NetworkManager.Device.Wireless") {
                let active = prop::<ObjectPath>(w, "ActiveAccessPoint");
                for ap in prop::<Vec<ObjectPath>>(w, "AccessPoints")
                    .unwrap_or_default()
                    .into_iter()
                    .take(64)
                {
                    let Some(p) = objects
                        .get(&ap)
                        .and_then(|v| v.get("org.freedesktop.NetworkManager.AccessPoint"))
                    else {
                        continue;
                    };
                    let mut bytes = prop::<Vec<u8>>(p, "Ssid").unwrap_or_default();
                    bytes.truncate(32);
                    let mut caption = clean(&String::from_utf8_lossy(&bytes));
                    if caption.is_empty() {
                        caption = "Hidden network".into()
                    }
                    if let Some(n) = prop::<u8>(p, "Strength").filter(|n| *n <= 100) {
                        caption.push_str(&format!(" · {n}%"))
                    }
                    if active.as_ref() == Some(&ap) {
                        v.label(format!("{caption} · Connected"))
                    } else {
                        let slash = ObjectPath::try_from("/").expect("constant path");
                        v.action(
                            caption,
                            NET,
                            NM,
                            "ActivateConnection",
                            Some((&slash, path, ap).to_variant()),
                        )
                    }
                }
            }
        }
    }
    if devices == 0 {
        v.label("No wired or Wi-Fi adapter")
    }
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absent_properties_never_enable_fabricated_actions() {
        let root = ObjectPath::try_from(NET).unwrap();
        let objs = Objects::from([(
            root,
            BTreeMap::from([(
                NM.into(),
                Props::from([
                    ("State".into(), 999u32.to_variant()),
                    ("WirelessEnabled".into(), "not-a-bool".to_variant()),
                ]),
            )]),
        )]);
        let v = snapshot(objs);
        assert!(v.commands.is_empty());
        assert_eq!(v.network_state, None);
    }
}
