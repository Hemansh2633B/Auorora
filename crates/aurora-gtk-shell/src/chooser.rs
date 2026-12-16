use super::*;

#[derive(Clone)]
enum Action {
    App(gio::AppInfo, Rc<aurora_shell_common::apps::App>),
    Place(PathBuf),
    Task(u64),
    Settings(&'static str),
    Answer(String),
    Desktop(&'static str),
}

type Entry = (String, String, Option<gio::Icon>, Action);
fn application_rows(shell: &Shell, mut catalog: Vec<aurora_shell_common::apps::App>) -> Vec<Entry> {
    let mut rows = vec![];
    let settings = shell.panel_settings.borrow();
    let favorites = &settings.favorites;
    let pinned: Vec<_> = favorites.split_whitespace().collect();

    catalog.sort_by_key(|a| {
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
    for entry in catalog {
        let Some(app) = entry.desktop_info().map(|a| a.upcast::<gio::AppInfo>()) else {
            continue;
        };
        let categories = app
            .downcast_ref::<gio::DesktopAppInfo>()
            .and_then(|a| a.categories())
            .map(|c| c.replace(';', " "))
            .unwrap_or_default();
        let detail = format!("{} {}", app.description().unwrap_or_default(), categories);
        rows.push((
            app.display_name().to_string(),
            detail,
            app.icon(),
            Action::App(app, Rc::new(entry)),
        ));
    }
    rows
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
    search.set_placeholder_text(Some(
        "Apps, @windows, places:, settings:, actions: or =math",
    ));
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
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let emojis = gtk::MenuButton::builder().label("Copy emoji…").build();
        let picker = gtk::EmojiChooser::new();
        let feedback = note.clone();
        picker.connect_emoji_picked(move |widget, value| {
            widget.clipboard().set_text(value);
            feedback.set_text("Emoji copied");
        });
        emojis.set_popover(Some(&picker));
        tools.append(&emojis);
        let button = gtk::Button::with_label("Show all workspaces");
        let peer = Rc::downgrade(shell);
        button.connect_clicked(move |_| {
            if let Some(s) = peer.upgrade() {
                s.send(&format!("3 overview {output}"));
            }
        });
        tools.append(&button);
        body.append(&tools);
    }
    w.set_child(Some(&body));
    let mut entries = vec![];
    let catalog = aurora_shell_common::apps::discover(&shell.panel_settings.borrow().favorites);
    for (id, title, app) in tasks {
        let icon = aurora_shell_common::apps::identify(&catalog, app)
            .and_then(aurora_shell_common::apps::App::desktop_info)
            .and_then(|a| a.icon());
        entries.push((
            format!("{title} · {app}"),
            String::new(),
            icon,
            Action::Task(*id),
        ));
    }
    if !switch {
        if gio::DesktopAppInfo::new("aurora-settings.desktop").is_some() {
            for &(section, description) in aurora_core::settings_catalog::SECTIONS {
                entries.push((
                    section.to_owned(),
                    description.to_owned(),
                    None,
                    Action::Settings(section),
                ));
            }
        }
        let mut places = vec![("Home", glib::home_dir())];
        for (name, dir) in [
            ("Desktop", glib::UserDirectory::Desktop),
            ("Documents", glib::UserDirectory::Documents),
            ("Downloads", glib::UserDirectory::Downloads),
            ("Pictures", glib::UserDirectory::Pictures),
            ("Music", glib::UserDirectory::Music),
            ("Videos", glib::UserDirectory::Videos),
        ] {
            if let Some(path) =
                glib::user_special_dir(dir).filter(|p| !places.iter().any(|(_, q)| p == q))
            {
                places.push((name, path));
            }
        }
        for (name, path) in places {
            entries.push((
                name.to_owned(),
                path.to_string_lossy().into_owned(),
                None,
                Action::Place(path),
            ));
        }
        for &(id, title, _) in aurora_core::bindings::DESKTOP_ACTIONS {
            entries.push((
                title.to_owned(),
                id.replace('_', " "),
                None,
                Action::Desktop(id),
            ));
        }
        let categories = gtk::ComboBoxText::new();
        categories.append_text("All categories");
        for name in catalog
            .iter()
            .flat_map(|a| a.categories.iter())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .take(128)
        {
            categories.append_text(name);
        }
        categories.set_active(Some(0));
        categories.update_property(&[gtk::accessible::Property::Label("Application categories")]);
        let input = search.clone();
        categories.connect_changed(move |c| {
            if c.active() == Some(0) {
                input.set_text("");
            } else if let Some(cat) = c.active_text() {
                input.set_text(&format!("category:{cat}"));
            }
            input.grab_focus();
        });
        body.append(&categories);
        entries.extend(application_rows(shell, catalog));
    }
    let entries = Rc::new(RefCell::new(entries));
    let actions = Rc::new(RefCell::new(Vec::new()));
    let populate = {
        let peer = Rc::downgrade(shell);
        let list = list.clone();
        let actions = actions.clone();
        let entries = entries.clone();
        move |text: &str| {
            while let Some(r) = list.row_at_index(0) {
                list.remove(&r)
            }
            let mut actions = actions.borrow_mut();
            actions.clear();
            let calc = text.strip_prefix('=').filter(|_| !switch);
            let result = calc.map(|expression| {
                let value = aurora_shell_common::calculator::answer(expression);
                (
                    value
                        .clone()
                        .unwrap_or_else(|| "Enter arithmetic or a compatible conversion".into()),
                    "Calculator".to_owned(),
                    None,
                    Action::Answer(value.unwrap_or_default()),
                )
            });
            let section = text.strip_prefix("settings:");
            let place = text.strip_prefix("places:");
            let desktop = text.strip_prefix("actions:");
            let query = section
                .or(desktop)
                .or(place)
                .unwrap_or_else(|| text.trim_start_matches('@'))
                .trim()
                .to_lowercase();
            let entries = entries.borrow();
            for (name, detail, icon, action) in result.iter().chain(entries.iter()) {
                let include = match action {
                    Action::Place(_) => {
                        place.is_some()
                            && aurora_core::settings_catalog::matches(name, detail, &query)
                    }
                    Action::Answer(_) => true,
                    Action::Desktop(_) => {
                        desktop.is_some()
                            && aurora_core::settings_catalog::matches(name, detail, &query)
                    }
                    Action::Settings(_) => {
                        !switch
                            && calc.is_none()
                            && section.is_some()
                            && aurora_core::settings_catalog::matches(name, detail, &query)
                    }
                    Action::Task(_) => {
                        (switch || text.starts_with('@'))
                            && format!("{name} {detail}").to_lowercase().contains(&query)
                    }
                    Action::App(_, entry) => {
                        !switch
                            && calc.is_none()
                            && section.is_none()
                            && desktop.is_none()
                            && place.is_none()
                            && !text.starts_with('@')
                            && query.strip_prefix("category:").map_or_else(
                                || entry.search.contains(&query),
                                |cat| {
                                    entry
                                        .categories
                                        .iter()
                                        .any(|v| v.eq_ignore_ascii_case(cat.trim()))
                                },
                            )
                    }
                };
                if !include {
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
                if let Action::App(app, entry) = action {
                    if let Some(desktop) = app.downcast_ref::<gio::DesktopAppInfo>() {
                        app_menu(&item, desktop, entry, peer.clone());
                        if app.supports_files() || app.supports_uris() {
                            let id = entry.id.clone();
                            let weak = peer.clone();
                            aurora_ui::file_clipboard::drop_files(&item, move |paths| {
                                let files =
                                    paths.iter().map(gio::File::for_path).collect::<Vec<_>>();
                                let id = id.clone();
                                let weak = weak.clone();
                                glib::spawn_future_local(async move {
                                    if aurora_shell_common::launch::open(&id, &files).await.is_ok()
                                    {
                                        if let Some(s) = weak.upgrade() {
                                            s.send("1 launcher 0");
                                        }
                                    }
                                });
                                true
                            });
                        }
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
    let populate = Rc::new(populate);
    populate("");
    if !switch {
        // Keep the visible result set current. Do not replace the focused
        // SearchEntry or let a disposed popup retain a global observer.
        let monitor = gio::AppInfoMonitor::get();
        let input = search.downgrade();
        let weak = Rc::downgrade(shell);
        let refill = populate.clone();
        let handler = monitor.connect_changed(move |_| {
            if let (Some(s), Some(input)) = (weak.upgrade(), input.upgrade()) {
                let catalog =
                    aurora_shell_common::apps::discover(&s.panel_settings.borrow().favorites);
                let mut rows = entries.borrow_mut();
                rows.retain(|r| !matches!(&r.3, Action::App(..)));
                rows.extend(application_rows(&s, catalog));
                drop(rows);
                refill(&input.text());
            }
        });
        let handler = RefCell::new(Some(handler));
        w.connect_unmap(move |_| {
            if let Some(id) = handler.take() {
                monitor.disconnect(id);
            }
        });
    }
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
            Some(Action::Place(path)) => {
                if let Some(files) = gio::DesktopAppInfo::new("org.aurora.Files.desktop") {
                    match files.launch(&[gio::File::for_path(path)], None::<&gio::AppLaunchContext>)
                    {
                        Ok(()) => shell.send("1 launcher 0"),
                        Err(e) => note.set_text(&format!("Cannot open folder: {e}")),
                    }
                } else {
                    note.set_text("Files is not installed");
                }
            }
            Some(Action::Desktop(id)) => shell.send(&format!("2 action {output} {id}")),
            Some(Action::Answer(value)) => {
                if !value.is_empty() {
                    if let Some(display) = gdk::Display::default() {
                        display.clipboard().set_text(value);
                        note.set_text("Result copied");
                    }
                }
            }
            Some(Action::Settings(section)) => {
                if let Some(app) = gio::DesktopAppInfo::new("aurora-settings.desktop") {
                    app.launch_action(section, None::<&gio::AppLaunchContext>);
                    shell.send("1 launcher 0");
                } else {
                    note.set_text("Settings is not installed");
                }
            }
            Some(Action::Task(id)) => shell.send(&format!("2 focus {output} {id}")),
            Some(Action::App(_, entry)) => {
                let id = entry.id.clone();
                let note = note.clone();
                let weak = Rc::downgrade(&shell);
                glib::spawn_future_local(async move {
                    let context = gdk::Display::default()
                        .map(|d| d.app_launch_context().upcast::<gio::AppLaunchContext>());
                    match aurora_shell_common::launch::open_with_context(&id, &[], context.as_ref())
                        .await
                    {
                        Ok(()) => {
                            if let Some(s) = weak.upgrade() {
                                if s.config.privacy.remember_launches {
                                    let mut recent = s.recent.borrow_mut();
                                    recent.retain(|r| r != id.as_str());
                                    recent.push_front(id.to_string());
                                    recent.truncate(12);
                                }
                                s.send("1 launcher 0");
                            }
                        }
                        Err(e) => note.set_text(&e),
                    }
                });
            }
            None => (),
        }
    });
    let click = activate.clone();
    list.connect_row_activated(move |_, r| click(r.index()));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(shell);
    let rows = list.clone();
    let window = w.downgrade();
    keys.connect_key_pressed(move |_, key, _, mods| {
        if !switch {
            if let Some(focus) = window
                .upgrade()
                .and_then(|w| gtk::prelude::GtkWindowExt::focus(&w))
            {
                if focus.ancestor(gtk::Popover::static_type()).is_some()
                    || ((focus.is::<gtk::Button>()
                        || focus.ancestor(gtk::MenuButton::static_type()).is_some())
                        && key != gdk::Key::Escape)
                {
                    return glib::Propagation::Proceed;
                }
            }
        }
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

/// Advertised desktop actions only. GIO owns Exec expansion just as for a
/// normal application launch; search strings never become command lines.
fn app_menu(
    row: &gtk::ListBoxRow,
    app: &gio::DesktopAppInfo,
    entry: &aurora_shell_common::apps::App,
    peer: std::rc::Weak<Shell>,
) {
    let group = gio::SimpleActionGroup::new();
    let menu = gio::Menu::new();
    for (i, id) in entry.actions.iter().take(16).enumerate() {
        let key = format!("action{i}");
        let a = gio::SimpleAction::new(&key, None);
        let title = app.action_name(id);
        menu.append(Some(&title), Some(&format!("desktop.{key}")));
        let id = id.to_string();
        let entry = entry.id.clone();
        let weak = peer.clone();
        a.connect_activate(move |_, _| {
            let (weak, entry, id) = (weak.clone(), entry.clone(), id.clone());
            let context = gdk::Display::default()
                .map(|d| d.app_launch_context().upcast::<gio::AppLaunchContext>());
            glib::spawn_future_local(async move {
                match aurora_shell_common::launch::desktop_action(&entry, &id, context.as_ref())
                    .await
                {
                    Ok(()) => {
                        if let Some(s) = weak.upgrade() {
                            s.send("1 launcher 0");
                        }
                    }
                    Err(_) => eprintln!("Desktop action unavailable"),
                }
            });
        });
        group.add_action(&a);
    }
    if menu.n_items() > 0 {
        row.insert_action_group("desktop", Some(&group));
        aurora_ui::context_menu(row, &menu);
    }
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
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Find a window, workspace or output…"));
    body.append(&search);
    let mut searchable = Vec::new();
    let mut commands = Vec::new();
    for r in rows {
        let name = state
            .spaces
            .iter()
            .find(|(n, _, _)| *n == r.ws)
            .map(|(_, name, _)| name.as_str())
            .unwrap_or("");
        let out = state
            .ids
            .iter()
            .find(|(_, v)| **v == r.out)
            .map(|(s, _)| s.as_str())
            .unwrap_or("output");
        let header = format!("Workspace {} · {name} · {out}", r.ws);
        let row = gtk::ListBoxRow::new();
        searchable.push((row.clone(), header.clone(), r.label.clone()));
        let text = gtk::Label::new(Some(&format!("{}\n{header}", r.label)));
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
    let count = commands.len() as i32;
    let filtered = list.clone();
    let empty = gtk::Label::new(Some("No matching windows"));
    body.append(&empty);
    empty.set_visible(false);
    search.connect_search_changed(move |entry| {
        let q = entry.text();
        let mut first = None;
        for (row, header, label) in &searchable {
            let found = aurora_core::settings_catalog::matches(label, header, &q);
            row.set_visible(found);
            if first.is_none() && found {
                first = Some(row);
            }
        }
        filtered.select_row(first);
        empty.set_visible(first.is_none() && !q.is_empty());
    });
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
                let visible: Vec<_> = (0..count)
                    .filter_map(|i| rows.row_at_index(i))
                    .filter(|r| r.is_visible())
                    .collect();
                if !visible.is_empty() {
                    let n = visible.len();
                    let from = visible
                        .iter()
                        .position(|r| Some(r) == rows.selected_row().as_ref())
                        .unwrap_or(0);
                    let index = if key == gdk::Key::Home {
                        0
                    } else if key == gdk::Key::Up {
                        (from + n - 1) % n
                    } else {
                        (from + 1) % n
                    };
                    rows.select_row(Some(&visible[index]));
                    // Keyboard navigation must move accessible focus as well
                    // as selection. Otherwise Home leaves AT in the search entry.
                    visible[index].grab_focus();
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
    }
    search.grab_focus();
    w
}
