use super::*;
pub(super) fn file_manager(app: &gtk::Application) {
    const NAME: &str = "org.freedesktop.FileManager1";
    let Some(bus) = app.dbus_connection() else {
        return;
    };
    let xml = gio::DBusNodeInfo::for_xml(include_str!("file-manager.xml"))
        .expect("static FileManager1 XML");
    let weak = app.downgrade();
    let result = bus
        .register_object("/org/freedesktop/FileManager1", &xml.interfaces()[0])
        .method_call(move |_, _, _, _, method, args, inv| {
            let Some(app) = weak.upgrade() else { return };
            if args.size() > 32768 {
                inv.return_dbus_error(
                    "org.freedesktop.DBus.Error.LimitsExceeded",
                    "Request too large",
                );
                return;
            }
            let Some((uris, _)) = args.get::<(Vec<String>, String)>() else {
                inv.return_dbus_error("org.freedesktop.DBus.Error.InvalidArgs", "Expected URIs");
                return;
            };
            if uris.len() > 128 {
                inv.return_dbus_error("org.freedesktop.DBus.Error.LimitsExceeded", "Too many URIs");
                return;
            }
            let mut groups = std::collections::BTreeMap::<PathBuf, Vec<gio::File>>::new();
            for uri in uris {
                let f = gio::File::for_uri(&uri);
                let Some(p) = f.path().filter(|p| p.is_absolute()) else {
                    inv.return_dbus_error(
                        "org.freedesktop.DBus.Error.InvalidArgs",
                        "Local URI required",
                    );
                    return;
                };
                let folder = if method == "ShowItems" {
                    p.parent().unwrap_or(&p).to_owned()
                } else {
                    p
                };
                groups.entry(folder).or_default().push(f);
            }
            if groups.len() > 8 || app.windows().len() + groups.len() > 16 {
                inv.return_dbus_error(
                    "org.freedesktop.DBus.Error.LimitsExceeded",
                    "Too many windows",
                );
                return;
            }
            for (p, items) in groups {
                let dir = gio::File::for_path(p);
                let items = if method == "ShowItems" { items } else { vec![] };
                if !reuse(&dir, &items) {
                    open_at(&app, dir, items)
                }
            }
            inv.return_value(None);
        })
        .build();
    if let Ok(reg) = result {
        let owner = gio::bus_own_name_on_connection(
            &bus,
            NAME,
            gio::BusNameOwnerFlags::DO_NOT_QUEUE,
            |_, _| {},
            |_, _| {},
        );
        let owned = RefCell::new(Some((reg, owner)));
        app.connect_shutdown(move |_| {
            if let Some((reg, id)) = owned.take() {
                gio::bus_unown_name(id);
                let _ = bus.unregister_object(reg);
            }
        });
    }
}
