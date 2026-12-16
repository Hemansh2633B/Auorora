//! Changes configure next login. Refresh never calls the login scheduler.
use aurora_shell_common::{
    apps,
    autostart::{self, session::Report},
};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};
struct View {
    list: gtk::Box,
    search: gtk::SearchEntry,
    note: gtk::Label,
    filter: gtk::DropDown,
    queued: Cell<bool>,
    monitors: RefCell<Vec<gio::FileMonitor>>,
}
impl View {
    fn queue(self: &Rc<Self>) {
        if self.queued.replace(true) {
            return;
        }
        let v = Rc::downgrade(self);
        glib::timeout_add_local_once(Duration::from_millis(180), move || {
            if let Some(v) = v.upgrade() {
                v.queued.set(false);
                v.refresh()
            }
        });
    }
    fn refresh(self: &Rc<Self>) {
        while let Some(w) = self.list.first_child() {
            self.list.remove(&w)
        }
        let mut paths = autostart::roots();
        if let Some(state) = std::env::var_os("AURORA_SESSION_STATE") {
            paths.push(state.into())
        }
        let mut monitors = self.monitors.borrow_mut();
        monitors.clear();
        let mut dirs = std::collections::BTreeSet::new();
        for path in paths {
            for p in path.ancestors().take(3) {
                if p.is_dir() && dirs.insert(p.to_owned()) {
                    if let Ok(m) = gio::File::for_path(p).monitor_directory(
                        gio::FileMonitorFlags::WATCH_MOVES,
                        gio::Cancellable::NONE,
                    ) {
                        let v = Rc::downgrade(self);
                        m.connect_changed(move |_, _, _, _| {
                            if let Some(v) = v.upgrade() {
                                v.queue()
                            }
                        });
                        monitors.push(m)
                    }
                }
            }
        }
        let report = Report::read().ok();
        let Ok(entries) = autostart::discover() else {
            self.note
                .set_text("Could not safely read the startup directories.");
            return;
        };
        let query = self.search.text().to_lowercase();
        let empty = entries.is_empty();
        for e in entries {
            let origin = if e.user { "User" } else { "System" };
            let record = report.as_ref().and_then(|r| r.entries.get(&e.id));
            let needs_attention = !matches!(
                e.decision,
                "eligible" | "hidden" | "desktop-filtered" | "condition-false"
            ) || record.is_some_and(|r| r.is_failure());
            let included = match self.filter.selected() {
                1 => e.decision == "eligible",
                2 => e.decision == "hidden",
                3 => needs_attention,
                4 => record.is_some_and(|r| r.backend == "systemd"),
                _ => true,
            };
            if !included {
                continue;
            }
            let current = record
                .map(|r| format!("{} · {}", r.backend, r.state))
                .unwrap_or_else(|| "No login record".into());
            let detail = format!(
                "{} · {} · {}\nNext login: {} · This login: {}",
                e.id,
                origin,
                ["Base desktop", "Desktop services", "Applications"][e.phase as usize],
                match e.decision {
                    "eligible" => "Enabled",
                    "hidden" => "Disabled",
                    s => s,
                },
                current
            );
            if !format!("{} {} {detail}", e.name, e.description)
                .to_lowercase()
                .contains(&query)
            {
                continue;
            }
            let source = format!(
                "Configuration root {} · {} lower-priority {} shadowed",
                e.root_priority + 1,
                e.shadowed,
                if e.shadowed == 1 { "entry" } else { "entries" }
            );
            let mut details = vec![source];
            if !e.after.is_empty() {
                details.push(format!("Starts after: {} (same phase)", e.after));
            }
            if e.dbus {
                details.push("Requests D-Bus application activation".to_owned());
            }
            if let Some(note) = record.and_then(|r| r.ordering_note.as_ref()) {
                details.push(note.replace('-', " "));
            }
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let icon = gtk::Image::from_icon_name(if e.icon.is_empty() {
                "application-x-executable-symbolic"
            } else {
                &e.icon
            });
            row.append(&icon);
            let label = gtk::Label::builder()
                .xalign(0.)
                .hexpand(true)
                .wrap(true)
                .label(format!("{}\n{}\n{}", e.name, e.description, detail))
                .build();
            let text = gtk::Box::new(gtk::Orientation::Vertical, 4);
            text.set_hexpand(true);
            text.append(&label);
            let more = gtk::Expander::new(Some("Startup details"));
            more.set_child(Some(
                &gtk::Label::builder()
                    .label(details.join("\n"))
                    .xalign(0.)
                    .wrap(true)
                    .selectable(true)
                    .build(),
            ));
            text.append(&more);
            row.append(&text);
            let btn = gtk::Button::with_label(if e.decision == "hidden" {
                "Enable"
            } else {
                "Disable"
            });
            btn.update_property(&[gtk::accessible::Property::Label(&format!(
                "{} {} at next login",
                if e.decision == "hidden" {
                    "Enable"
                } else {
                    "Disable"
                },
                e.id
            ))]);
            btn.set_sensitive(e.can_toggle());
            let v = Rc::downgrade(self);
            let entry = e.clone();
            btn.connect_clicked(move |_| {
                if let Some(v) = v.upgrade() {
                    v.note.set_text(if entry.toggle().is_ok() {
                        "Saved for next login."
                    } else {
                        "Not changed; refresh and check permissions."
                    });
                    v.queue()
                }
            });
            row.append(&btn);
            if record.is_some_and(|r| r.state == "pending") {
                let skip = gtk::Button::with_label("Skip this login");
                let id = e.id.clone();
                let v = Rc::downgrade(self);
                skip.set_tooltip_text(Some("Do not dispatch this pending entry from Aurora. Keep next-login preferences unchanged."));
                skip.connect_clicked(move |_|{if let Some(v)=v.upgrade(){v.note.set_text(if autostart::session::skip_pending(&id).is_ok(){"Skipped by Aurora for this login only."}else{"Too late to skip, or the session changed. No application was stopped."});v.queue()}});
                row.append(&skip);
            }
            if e.removable() {
                let rm = gtk::Button::with_label("Remove");
                let v = Rc::downgrade(self);
                rm.connect_clicked(move |_| {
                    if let Some(v) = v.upgrade() {
                        if e.remove().is_err() {
                            v.note.set_text("Not removed; entry changed.")
                        }
                        v.queue()
                    }
                });
                row.append(&rm)
            }
            self.list.append(&row)
        }
        if self.list.first_child().is_none() {
            self.list.append(&gtk::Label::new(Some(if empty {
                "No startup applications are configured."
            } else {
                "No startup applications match this filter."
            })));
        }
    }
}
pub fn build(page: &gtk::Box) {
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Filter by name, origin, phase or status")
        .build();
    let note = gtk::Label::builder()
        .wrap(true)
        .xalign(0.)
        .label("Changes take effect at next login. Submitted does not mean still running.")
        .build();
    let list = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.append(&note);
    page.append(&search);
    let filter = gtk::DropDown::from_strings(&[
        "All applications",
        "Enabled for next login",
        "Disabled for next login",
        "Needs attention",
        "Managed by systemd this login",
    ]);
    filter.update_property(&[gtk::accessible::Property::Label(
        "Filter startup applications",
    )]);
    page.append(&filter);
    let add = gtk::Button::with_label("Add installed application…");
    page.append(&add);
    page.append(&list);
    let v = Rc::new(View {
        list,
        search: search.clone(),
        filter: filter.clone(),
        note,
        queued: Cell::new(false),
        monitors: Default::default(),
    });
    let w = Rc::downgrade(&v);
    filter.connect_selected_notify(move |_| {
        if let Some(v) = w.upgrade() {
            v.queue()
        }
    });
    let w = Rc::downgrade(&v);
    search.connect_search_changed(move |_| {
        if let Some(v) = w.upgrade() {
            v.queue()
        }
    });
    let w = Rc::downgrade(&v);
    add.connect_clicked(move |button| {
        let Some(v) = w.upgrade() else { return };
        let apps = apps::discover("");
        let names: Vec<_> = apps.iter().map(|a| a.name.as_str()).collect();
        let select = gtk::DropDown::from_strings(&names);
        select.set_enable_search(true);
        let dialog = gtk::Dialog::builder()
            .modal(true)
            .title("Start application at next login?")
            .build();
        if let Some(win) = button.root().and_downcast::<gtk::Window>() {
            dialog.set_transient_for(Some(&win))
        }
        dialog.content_area().append(&select);
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog.add_button("Add", gtk::ResponseType::Accept);
        dialog.connect_response(move |d, r| {
            if r == gtk::ResponseType::Accept {
                if let Some(a) = apps.get(select.selected() as usize) {
                    v.note.set_text(if autostart::add_installed(&a.id).is_ok() {
                        "Added for next login."
                    } else {
                        "Not added: existing entry or unsupported source."
                    });
                    v.queue()
                }
            }
            d.close()
        });
        dialog.present()
    });
    page.connect_map(move |_| v.refresh());
}
