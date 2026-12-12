use super::*;
pub(super) fn snapshot(objects: Objects) -> View {
    let mut v = View::default();
    let mut adapters = 0;
    for (path, ifaces) in objects.iter().take(512) {
        let Some(p) = ifaces.get("org.bluez.Adapter1") else {
            continue;
        };
        adapters += 1;
        if adapters > 8 {
            break;
        }
        let alias =
            clean(&prop::<String>(p, "Alias").unwrap_or_else(|| "Bluetooth adapter".into()));
        v.label(alias);
        if let Some(on) = prop::<bool>(p, "Powered") {
            v.action(
                if on {
                    "Turn off Bluetooth"
                } else {
                    "Turn on Bluetooth"
                },
                path,
                PROPS,
                "Set",
                Some(("org.bluez.Adapter1", "Powered", (!on).to_variant()).to_variant()),
            );
            if on {
                let scanning = prop::<bool>(p, "Discovering") == Some(true);
                v.action(
                    if scanning {
                        "Stop discovery"
                    } else {
                        "Discover devices"
                    },
                    path,
                    "org.bluez.Adapter1",
                    if scanning {
                        "StopDiscovery"
                    } else {
                        "StartDiscovery"
                    },
                    None,
                )
            }
        }
        for (dev, ifaces) in objects.iter().take(512) {
            let Some(d) = ifaces.get("org.bluez.Device1") else {
                continue;
            };
            if prop::<ObjectPath>(d, "Adapter").as_ref() != Some(path) {
                continue;
            }
            let alias = clean(&prop::<String>(d, "Alias").unwrap_or_else(|| "Device".into()));
            let paired = prop::<bool>(d, "Paired");
            let connected = prop::<bool>(d, "Connected");
            v.label(format!(
                "{alias} · {} · {}",
                match paired {
                    Some(true) => "Paired",
                    Some(false) => "Not paired",
                    None => "Pairing unknown",
                },
                match connected {
                    Some(true) => "Connected",
                    Some(false) => "Disconnected",
                    None => "Connection unknown",
                }
            ));
            if paired == Some(false) && v.commands.len() < 256 {
                v.commands.push(Command {
                    label: "Pair".into(),
                    confirmation: Some(alias.clone()),
                    path: dev.to_string(),
                    iface: "org.bluez.Device1",
                    method: "Pair",
                    params: None,
                });
            }
            if paired == Some(true) {
                if let Some(c) = connected {
                    let method = if c { "Disconnect" } else { "Connect" };
                    v.action(method, dev, "org.bluez.Device1", method, None)
                }
                if let Some(t) = prop::<bool>(d, "Trusted") {
                    if v.commands.len() < 256 {
                        let title = if t {
                            "Stop trusting device"
                        } else {
                            "Trust device"
                        };
                        v.commands.push(Command {
                            label: title.into(),
                            confirmation: Some(alias.clone()),
                            path: dev.to_string(),
                            iface: PROPS,
                            method: "Set",
                            params: Some(
                                ("org.bluez.Device1", "Trusted", (!t).to_variant()).to_variant(),
                            ),
                        })
                    }
                }
                if v.commands.len() < 256 {
                    v.commands.push(Command {
                        label: "Forget device".into(),
                        confirmation: Some(alias),
                        path: path.to_string(),
                        iface: "org.bluez.Adapter1",
                        method: "RemoveDevice",
                        params: Some((dev,).to_variant()),
                    })
                }
            }
        }
    }
    if adapters == 0 {
        v.label("No Bluetooth adapter")
    }
    v
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairing_is_not_trust_or_connect() {
        let adapter = ObjectPath::try_from("/org/bluez/hci0").unwrap();
        let device = ObjectPath::try_from("/org/bluez/hci0/dev_fixture").unwrap();
        for paired in [false, true] {
            let objs = Objects::from([
                (
                    adapter.clone(),
                    BTreeMap::from([("org.bluez.Adapter1".into(), Props::new())]),
                ),
                (
                    device.clone(),
                    BTreeMap::from([(
                        "org.bluez.Device1".into(),
                        Props::from([
                            ("Adapter".into(), adapter.to_variant()),
                            ("Alias".into(), "Synthetic device".to_variant()),
                            ("Paired".into(), paired.to_variant()),
                            ("Connected".into(), false.to_variant()),
                            ("Trusted".into(), false.to_variant()),
                        ]),
                    )]),
                ),
            ]);
            let view = snapshot(objs);
            assert_eq!(view.commands.iter().any(|c| c.method == "Pair"), !paired);
            assert_eq!(view.commands.iter().any(|c| c.method == "Connect"), paired);
            assert_eq!(
                view.commands.iter().any(|c| c.label == "Trust device"
                    && c.confirmation.as_deref() == Some("Synthetic device")),
                paired
            );
        }
    }
}
