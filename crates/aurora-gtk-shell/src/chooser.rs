use super::*;

#[derive(Clone)]
enum Action {
    App(gio::AppInfo),
    Task(u64),
}

pub(super) fn chooser(
    shell: &Rc<Shell>,
    mon: &gdk::Monitor,
    output: u64,
    tasks: &[(u64, String, String)],
    switch: bool,
    backward: bool,
) -> gtk::Window {
    let title = if switch {
        "Switch windows"
    } else {
        "Applications"
    };
    let w = layer(mon, title, Layer::Overlay, KeyboardMode::Exclusive);
    w.set_default_size(420, 320);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    body.set_margin_start(12);
    body.set_margin_end(12);
    body.set_margin_top(10);
    body.set_margin_bottom(10);
    let heading = gtk::Label::new(Some(&format!(
        "{title} · {}",
        mon.connector().unwrap_or_default()
    )));
    heading.set_xalign(0.);
    heading.add_css_class("heading");
    body.append(&heading);
    let search = gtk::SearchEntry::new();
    search.update_property(&[gtk::accessible::Property::Label(
        "Search applications and windows",
    )]);
    search.set_placeholder_text(Some("Search applications or @windows"));
    body.append(&search);
    search.set_visible(!switch);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .build(),
    );
    let note = gtk::Label::new(None);
    note.set_wrap(true);
    body.append(&note);
    if !switch {
        let button = gtk::Button::with_label("Show all workspaces");
        let peer = Rc::downgrade(shell);
        button.connect_clicked(move |_| {
            if let Some(s) = peer.upgrade() {
                s.send(&format!("3 overview {output}"));
            }
        });
        body.append(&button);
    }
    w.set_child(Some(&body));
    let mut entries = vec![];
    for (id, title, app) in tasks {
        let icon = gio::DesktopAppInfo::new(&format!("{app}.desktop")).and_then(|a| a.icon());
        entries.push((
            format!("{title} · {app}"),
            String::new(),
            icon,
            Action::Task(*id),
        ));
    }
    if !switch {
        let favorites = &shell.config.shell.favorites;
        let pinned: Vec<_> = favorites.split_whitespace().collect();
        let mut apps = aurora_shell_common::apps::discover(favorites);
        apps.sort_by_key(|a| {
            (
                pinned
                    .iter()
                    .position(|id| *id == a.id)
                    .unwrap_or(usize::MAX),
                shell
                    .recent
                    .borrow()
                    .iter()
                    .position(|id| *id == a.id)
                    .unwrap_or(usize::MAX),
            )
        });
        for entry in apps {
            let Some(app) = gio::DesktopAppInfo::from_filename(entry.path())
                .map(|a| a.upcast::<gio::AppInfo>())
            else {
                continue;
            };
            let categories = app
                .downcast_ref::<gio::DesktopAppInfo>()
                .and_then(|a| a.categories())
                .map(|c| c.replace(';', " "))
                .unwrap_or_default();
            let detail = format!("{} {}", app.description().unwrap_or_default(), categories);
            entries.push((
                app.display_name().to_string(),
                detail,
                app.icon(),
                Action::App(app),
            ));
        }
    }
    let actions = Rc::new(RefCell::new(Vec::new()));
    let populate = {
        let peer = Rc::downgrade(shell);
        let list = list.clone();
        let actions = actions.clone();
        move |text: &str| {
            while let Some(r) = list.row_at_index(0) {
                list.remove(&r)
            }
            let mut actions = actions.borrow_mut();
            actions.clear();
            let query = text.trim_start_matches('@').trim().to_lowercase();
            for (name, detail, icon, action) in &entries {
                if matches!(action, Action::Task(_)) != (switch || text.starts_with('@'))
                    || !format!("{name} {detail}").to_lowercase().contains(&query)
                {
                    continue;
                }
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let im = icon
                    .as_ref()
                    .map(gtk::Image::from_gicon)
                    .unwrap_or_else(|| {
                        gtk::Image::from_icon_name("application-x-executable-symbolic")
                    });
                row.append(&im);
                let label = gtk::Label::new(Some(name));
                label.set_xalign(0.);

                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
                content.append(&label);
                row.append(&content);
                row.set_margin_start(6);
                row.set_margin_end(6);
                row.set_margin_top(4);
                row.set_margin_bottom(4);
                if !detail.trim().is_empty() {
                    let hint = gtk::Label::new(Some(detail.trim()));
                    hint.add_css_class("dim-label");
                    hint.set_xalign(0.);
                    hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
                    content.append(&hint);
                    row.set_tooltip_text(Some(detail));
                }
                let item = gtk::ListBoxRow::new();
                item.set_child(Some(&row));
                item.update_property(&[
                    gtk::accessible::Property::Label(name),
                    gtk::accessible::Property::Description(detail),
                ]);
                if let Action::Task(id) = action {
                    if let Some(shell) = peer.upgrade() {
                        task_menu(
                            &item,
                            &shell,
                            format!("3 task {output} {id}"),
                            shell.state.borrow().ws,
                        );
                    }
                }
                list.append(&item);
                actions.push(action.clone());
                if actions.len() == 128 {
                    break;
                }
            }
            list.select_row(list.row_at_index(0).as_ref());
        }
    };
    populate("");
    search.connect_changed(move |s| populate(&s.text()));
    if switch {
        let n = actions.borrow().len() as i32;
        if n > 1 {
            list.select_row(list.row_at_index(if backward { n - 1 } else { 1 }).as_ref());
        }
    }
    let weak = Rc::downgrade(shell);
    let activate = Rc::new(move |index: i32| {
        let Some(shell) = weak.upgrade() else { return };
        match actions.borrow().get(index as usize) {
            Some(Action::Task(id)) => shell.send(&format!("2 focus {output} {id}")),
            Some(Action::App(a)) => match a.launch(&[], None::<&gio::AppLaunchContext>) {
                Ok(()) => {
                    if let Some(id) = a.id().filter(|_| shell.config.privacy.remember_launches) {
                        let mut recent = shell.recent.borrow_mut();
                        recent.retain(|r| r != id.as_str());
                        recent.push_front(id.to_string());
                        recent.truncate(12);
                    }
                    shell.send("1 launcher 0");
                }
                Err(e) => note.set_text(&format!("Cannot launch {}: {e}", a.display_name())),
            },
            None => (),
        }
    });
    let click = activate.clone();
    list.connect_row_activated(move |_, r| click(r.index()));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(shell);
    let rows = list.clone();
    keys.connect_key_pressed(move |_, key, _, mods| {
        let index = rows.selected_row().map_or(0, |r| r.index());
        match key {
            gdk::Key::Escape => {
                if let Some(s) = weak.upgrade() {
                    s.send("1 launcher 0")
                }
            }
            gdk::Key::Return | gdk::Key::KP_Enter => activate(index),
            gdk::Key::Up | gdk::Key::Down | gdk::Key::Tab | gdk::Key::ISO_Left_Tab
                if switch || matches!(key, gdk::Key::Up | gdk::Key::Down) =>
            {
                let previous = key == gdk::Key::Up
                    || key == gdk::Key::ISO_Left_Tab
                    || mods.contains(gdk::ModifierType::SHIFT_MASK);
                let n = rows.observe_children().n_items() as i32;
                if n > 0 {
                    if let Some(row) =
                        rows.row_at_index((index + if previous { -1 } else { 1 }).rem_euclid(n))
                    {
                        rows.select_row(Some(&row));
                        if switch {
                            row.grab_focus();
                        }
                    }
                }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    w.add_controller(keys);
    w.present();
    if switch {
        if let Some(r) = list.selected_row() {
            r.grab_focus();
        }
    } else {
        search.grab_focus();
    }
    w
}

fn task_menu(widget: &gtk::ListBoxRow, shell: &Rc<Shell>, prefix: String, workspace: u8) {
    let group = gio::SimpleActionGroup::new();
    let invoke = gio::SimpleAction::new("perform", Some(glib::VariantTy::STRING));
    let weak = Rc::downgrade(shell);
    invoke.connect_activate(move |_, v| {
        if let (Some(shell), Some(op)) = (weak.upgrade(), v.and_then(|v| v.str())) {
            shell.send(&format!("{prefix} {op}"));
        }
    });
    group.add_action(&invoke);
    widget.insert_action_group("task", Some(&group));
    let menu = gio::Menu::new();
    let add = |m: &gio::Menu, label: &str, op: &str| {
        let item = gio::MenuItem::new(Some(label), None);
        item.set_action_and_target_value(Some("task.perform"), Some(&op.to_variant()));
        m.append_item(&item);
    };
    for (label, op) in [
        ("Raise or restore", "focus"),
        ("Minimize", "minimize"),
        ("Toggle maximize", "maximize"),
        ("Toggle fullscreen", "fullscreen"),
        ("Tile or float", "float"),
    ] {
        add(&menu, label, op);
    }
    let snap = gio::Menu::new();
    for op in [
        "left",
        "right",
        "top-left",
        "top-right",
        "bottom-left",
        "bottom-right",
    ] {
        add(&snap, &op.replace('-', " "), &format!("snap-{op}"));
    }
    menu.append_submenu(Some("Snap to…"), &snap);
    let state = shell.state.borrow();
    if state.ids.len() > 1 {
        add(&menu, "Move to other output", "output");
    }
    for (label, prefix) in [
        ("Move to workspace…", "send"),
        ("Move and follow…", "follow"),
    ] {
        let spaces = gio::Menu::new();
        for (n, name, _) in &state.spaces {
            if *n != workspace {
                add(
                    &spaces,
                    &format!("Workspace {name}"),
                    &format!("{prefix}-{n}"),
                );
            }
        }
        if spaces.n_items() > 0 {
            menu.append_submenu(Some(label), &spaces);
        }
    }
    aurora_ui::context_menu(widget, &menu);
}

/// A bounded metadata view; actions name the observed membership, not a row index.
pub(super) fn overview(shell: &Rc<Shell>, mon: &gdk::Monitor, rows: &[OverviewRow]) -> gtk::Window {
    let w = layer(
        mon,
        "Task overview",
        Layer::Overlay,
        KeyboardMode::Exclusive,
    );
    w.set_default_size(420, 320);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let title = if rows.is_empty() {
        "No open windows"
    } else {
        "Task overview · up to 40 windows"
    };
    body.append(&gtk::Label::new(Some(title)));
    let list = gtk::ListBox::new();
    let state = shell.state.borrow();
    let mut group = None;
    let mut commands = Vec::new();
    for r in rows {
        let key = (r.ws, r.out);
        let out = state
            .ids
            .iter()
            .find(|(_, v)| **v == r.out)
            .map(|(s, _)| s.as_str())
            .unwrap_or("output");
        let header = format!("Workspace {} · {out}", r.ws);
        let row = gtk::ListBoxRow::new();
        if group != Some(key) {
            row.set_header(Some(&gtk::Label::new(Some(&header))));
            group = Some(key);
        }
        let text = gtk::Label::new(Some(&r.label));
        text.set_ellipsize(gtk::pango::EllipsizeMode::End);
        text.set_xalign(0.);
        row.set_child(Some(&text));
        row.update_property(&[gtk::accessible::Property::Label(&format!(
            "{header}: {}",
            r.label
        ))]);
        let command = format!("3 visit {} {} {}", r.ws, r.out, r.id);
        task_menu(&row, shell, command.clone(), r.ws);
        commands.push(command);
        list.append(&row);
    }
    let peer = Rc::downgrade(shell);
    list.connect_row_activated(move |_, row| {
        if let (Some(s), Some(command)) = (peer.upgrade(), commands.get(row.index() as usize)) {
            s.send(&format!("{command} focus"));
        }
    });
    let keys = gtk::EventControllerKey::new();
    let peer = Rc::downgrade(shell);
    let rows = list.clone();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        match key {
            gdk::Key::Escape => {
                if let Some(s) = peer.upgrade() {
                    s.send("1 launcher 0");
                }
            }
            gdk::Key::Home | gdk::Key::Up | gdk::Key::Down => {
                let n = rows.observe_children().n_items() as i32;
                if n > 0 {
                    let from = rows.selected_row().map_or(0, |r| r.index());
                    let index = if key == gdk::Key::Home {
                        0
                    } else {
                        (from + if key == gdk::Key::Up { -1 } else { 1 }).rem_euclid(n)
                    };
                    if let Some(r) = rows.row_at_index(index) {
                        rows.select_row(Some(&r));
                        r.grab_focus();
                    }
                }
            }
            gdk::Key::Return | gdk::Key::KP_Enter => {
                if let Some(r) = rows.selected_row() {
                    gtk::prelude::WidgetExt::activate(&r);
                }
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    w.add_controller(keys);
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .build(),
    );
    w.set_child(Some(&body));
    w.present();
    if let Some(row) = list.row_at_index(0) {
        list.select_row(Some(&row));
        row.grab_focus();
    }
    w
}
