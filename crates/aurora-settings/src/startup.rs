//! Changes configure next login. Refresh never calls the login scheduler.
use aurora_shell_common::{
    apps,
    autostart::{self, session::Report},
};
use gtk::{gio, glib, prelude::*};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};
struct Snapshot {
    entries: Vec<autostart::Entry>,
    report: Option<Report>,
}
// Observe directory replacements through parents, but ignore unrelated events
// from broad ancestors such as HOME and XDG_RUNTIME_DIR.
fn relevant(changed: &Path, roots: &[PathBuf], state: Option<&Path>) -> bool {
    roots.iter().any(|dir|dir.starts_with(changed)
        || (changed.parent()==Some(dir.as_path()) && changed.extension().is_some_and(|s|s=="desktop"))
        || changed.parent()==dir.parent()) // simple KConfig condition files
    || state.is_some_and(|dir|dir.starts_with(changed)||["autostart.json","children.json","startup-admission"].iter().any(|s|changed.starts_with(dir.join(s))))
}
struct View {
    list: gtk::Box,
    search: gtk::SearchEntry,
    note: gtk::Label,
    filter: gtk::DropDown,
    queued: Cell<bool>,
    loading: Cell<bool>,
    dirty: Cell<bool>,
    snapshot: RefCell<Option<Snapshot>>,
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
        if self.loading.replace(true) {
            self.dirty.set(true);
            return;
        }
        let roots = Rc::new(autostart::roots());
        let state = std::env::var_os("AURORA_SESSION_STATE").map(PathBuf::from);
        let mut paths = roots.as_ref().clone();
        if let Some(s) = &state {
            paths.push(s.clone());
            paths.push(s.join("startup-admission"));
        }
        let mut monitors = Vec::new();
        let mut dirs = std::collections::BTreeSet::new();
        for path in paths.into_iter().take(34) {
            for dir in path.ancestors().take(3) {
                if dirs.insert(dir.to_owned()) {
                    if let Ok(m) = gio::File::for_path(dir).monitor_directory(
                        gio::FileMonitorFlags::WATCH_MOVES,
                        gio::Cancellable::NONE,
                    ) {
                        let v = Rc::downgrade(self);
                        let roots = roots.clone();
                        let state = state.clone();
                        m.connect_changed(move |_, file, other, _| {
                            if [Some(file), other]
                                .into_iter()
                                .flatten()
                                .filter_map(|f| f.path())
                                .any(|p| relevant(&p, &roots, state.as_deref()))
                            {
                                if let Some(v) = v.upgrade() {
                                    v.queue()
                                }
                            }
                        });
                        monitors.push(m);
                    }
                }
            }
        }
        self.monitors.replace(monitors);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let result = gio::spawn_blocking(|| {
                autostart::discover().map(|entries| Snapshot {
                    entries,
                    report: Report::read().ok(),
                })
            })
            .await;
            let Some(v) = weak.upgrade() else { return };
            v.loading.set(false);
            v.snapshot.replace(result.ok().and_then(Result::ok));
            v.render();
            if v.dirty.replace(false) {
                v.queue();
            }
        });
    }
    fn render(self: &Rc<Self>) {
        while let Some(w) = self.list.first_child() {
            self.list.remove(&w)
        }
        let cache = self.snapshot.borrow();
        let Some(Snapshot { entries, report }) = cache.as_ref() else {
            self.list.append(&gtk::Label::new(Some(
                "Startup applications are not available.",
            )));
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
                let e = e.clone();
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
async fn choose_program(win: gtk::Window, v: Rc<View>) {
    let chooser = gtk::FileChooserDialog::new(
        Some("Choose a local executable"),
        Some(&win),
        gtk::FileChooserAction::Open,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Review…", gtk::ResponseType::Accept),
        ],
    );
    chooser.set_modal(true);
    let path = if chooser.run_future().await == gtk::ResponseType::Accept {
        chooser.file().and_then(|f| f.path())
    } else {
        None
    };
    chooser.destroy();
    let Some(path) = path else { return };
    let Ok(Ok(choice)) =
        gio::spawn_blocking(move || autostart::ProgramChoice::prepare(&path)).await
    else {
        v.note
            .set_text("Not added: choose a supported, executable local file.");
        return;
    };
    let confirm = gtk::MessageDialog::builder()
        .transient_for(&win)
        .modal(true)
        .text("Run this program at each login?")
        .secondary_text(format!(
            "{}\n\nIt will run as you, with no arguments. It will not start now.",
            choice.path().display()
        ))
        .build();
    confirm.add_buttons(&[
        ("Cancel", gtk::ResponseType::Cancel),
        ("Add for next login", gtk::ResponseType::Accept),
    ]);
    confirm.set_default_response(gtk::ResponseType::Cancel);
    let accepted = confirm.run_future().await == gtk::ResponseType::Accept;
    confirm.destroy();
    if accepted {
        let ok = matches!(
            gio::spawn_blocking(move || choice.save_confirmed()).await,
            Ok(Ok(()))
        );
        v.note.set_text(if ok {
            "Added for next login."
        } else {
            "Not added: file changed, entry already exists, or access was denied."
        });
        v.queue();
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
    let program = gtk::Button::with_label("Add local executable…");
    page.append(&program);
    page.append(&list);
    let v = Rc::new(View {
        list,
        search: search.clone(),
        filter: filter.clone(),
        note,
        queued: Cell::new(false),
        loading: Cell::new(false),
        dirty: Cell::new(false),
        snapshot: Default::default(),
        monitors: Default::default(),
    });
    let w = Rc::downgrade(&v);
    filter.connect_selected_notify(move |_| {
        if let Some(v) = w.upgrade() {
            v.render()
        }
    });
    let w = Rc::downgrade(&v);
    search.connect_search_changed(move |_| {
        if let Some(v) = w.upgrade() {
            v.render()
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
    let w = Rc::downgrade(&v);
    program.connect_clicked(move |b| {
        if let (Some(v), Some(win)) = (w.upgrade(), b.root().and_downcast::<gtk::Window>()) {
            glib::spawn_future_local(choose_program(win, v));
        }
    });
    page.connect_map(move |_| v.refresh());
}
