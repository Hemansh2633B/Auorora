use aurora_system_services::{watch_interactive, Prompt, Service, Watch};
use gtk::{glib, prelude::*};
use std::rc::Rc;
pub fn attach(window: &gtk::Window, page: &gtk::Box, service: Service) -> Watch {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    if matches!(service, Service::KeyboardLight) {
        page.prepend(&body);
    } else {
        page.append(&body);
    }
    let note = gtk::Label::builder()
        .wrap(true)
        .xalign(0.)
        .label("Looking for service…")
        .build();
    page.append(&note);
    let parent = window.downgrade();
    let host = parent.clone();
    let prompt: Prompt = Rc::new(move |text, cancel, answer| {
        let Some(window) = host.upgrade() else {
            answer(false);
            return;
        };
        let d = gtk::MessageDialog::builder()
            .transient_for(&window)
            .modal(true)
            .text(text)
            .build();
        d.add_buttons(&[
            ("_Reject", gtk::ResponseType::Cancel),
            ("_Confirm", gtk::ResponseType::Ok),
        ]);
        d.set_default_response(gtk::ResponseType::Cancel);
        let weak = d.downgrade();
        let handler = cancel.connect_cancelled_local(move |_| {
            if let Some(d) = weak.upgrade() {
                d.response(gtk::ResponseType::Cancel)
            }
        });
        glib::spawn_future_local(async move {
            let ok = !cancel.is_cancelled() && d.run_future().await == gtk::ResponseType::Ok;
            if let Some(h) = handler {
                cancel.disconnect_cancelled(h)
            }
            d.destroy();
            answer(ok && !cancel.is_cancelled())
        });
    });
    watch_interactive(service, Some(prompt), move |result, permit| {
        while let Some(child) = body.first_child() {
            body.remove(&child)
        }
        let view = match result {
            Ok(view) => view,
            Err(err) => {
                note.set_text(&err);
                return;
            }
        };
        note.set_text("");
        for line in view.lines {
            body.append(
                &gtk::Label::builder()
                    .label(line)
                    .xalign(0.)
                    .wrap(true)
                    .build(),
            )
        }
        if let Some(light) = view.keyboard_light {
            let (max, level) = light.levels();
            let scale =
                gtk::Scale::with_range(gtk::Orientation::Horizontal, 0., f64::from(max), 1.);
            scale.set_value(f64::from(level));
            scale.set_digits(0);
            scale.set_draw_value(true);
            scale.update_property(&[gtk::accessible::Property::Label("Keyboard backlight level")]);
            body.append(&scale);
            let apply = gtk::Button::with_label("Set keyboard backlight");
            let permit = permit.clone();
            let note = note.clone();
            apply.connect_clicked(move |_| {
                if let Some(cmd) = light.set(scale.value().round() as i32) {
                    let note = note.clone();
                    permit.invoke(&cmd, move |r| {
                        if let Err(e) = r {
                            note.set_text(&e);
                        }
                    });
                }
            });
            body.append(&apply);
        }
        for cmd in view.commands {
            let button = gtk::Button::with_label(&cmd.label);
            let ticket = permit.clone();
            let parent = parent.clone();
            let note = note.clone();
            button.connect_clicked(move |button| {
                let Some(window) = parent.upgrade() else {
                    return;
                };
                let ticket = ticket.clone();
                let cmd = cmd.clone();
                let button = button.clone();
                let note = note.clone();
                glib::spawn_future_local(async move {
                    button.set_sensitive(false);
                    if let Some(alias) = &cmd.confirmation {
                        let d = gtk::MessageDialog::builder()
                            .transient_for(&window)
                            .modal(true)
                            .text(format!("{}?", cmd.label))
                            .secondary_text(alias)
                            .build();
                        d.add_buttons(&[
                            ("_Cancel", gtk::ResponseType::Cancel),
                            (&cmd.label, gtk::ResponseType::Ok),
                        ]);
                        d.set_default_response(gtk::ResponseType::Cancel);
                        let response = d.run_future().await;
                        d.destroy();
                        if response != gtk::ResponseType::Ok {
                            button.set_sensitive(true);
                            return;
                        }
                    }
                    if button.parent().is_none() {
                        return;
                    }
                    ticket.invoke(&cmd, move |r| {
                        button.set_sensitive(true);
                        if let Err(e) = r {
                            note.set_text(&e)
                        }
                    });
                });
            });
            body.append(&button);
        }
    })
}
pub fn audio(page: &gtk::Box) -> aurora_system_services::audio::Mixer {
    use aurora_system_services::audio::{monitor, Action, Kind};
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    page.append(&body);
    body.append(&gtk::Label::new(Some("Connecting to PipeWire…")));
    monitor(false, move |result, ticket| {
        while let Some(c) = body.first_child() {
            body.remove(&c)
        }
        let rows = match result {
            Ok(r) => r,
            Err(s) => {
                body.append(&gtk::Label::new(Some(s)));
                return;
            }
        };
        if rows.is_empty() {
            body.append(&gtk::Label::new(Some("No audio devices or streams")))
        }
        for row in rows {
            body.append(
                &gtk::Label::builder()
                    .xalign(0.)
                    .wrap(true)
                    .label(format!(
                        "{}: {}{}",
                        row.kind.name(),
                        row.title,
                        if row.default { " · Default" } else { "" }
                    ))
                    .build(),
            );
            let bar = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .min_children_per_line(1)
                .build();
            let mut buttons = vec![];
            if let Some(p) = row.percent {
                bar.insert(&gtk::Label::new(Some(&format!("{p}%"))), -1);
                buttons.push((
                    "Decrease volume",
                    Action::Volume(p.saturating_sub(5).min(100)),
                ));
                buttons.push((
                    "Increase volume",
                    Action::Volume(p.saturating_add(5).min(100)),
                ))
            }
            if let Some(m) = row.mute {
                buttons.push((if m { "Unmute" } else { "Mute" }, Action::Mute(!m)))
            }
            if !row.default && matches!(row.kind, Kind::Sink | Kind::Source) {
                buttons.push(("Make default", Action::Default))
            }
            for (label, op) in buttons {
                let b = gtk::Button::with_label(label);
                b.set_sensitive(row.actionable());
                let t = ticket.clone();
                let r = row.clone();
                b.connect_clicked(move |b| {
                    let (t, r, b) = (t.clone(), r.clone(), b.clone());
                    b.set_sensitive(false);
                    glib::spawn_future_local(async move {
                        if let Err(s) = t.invoke(&r, op).await {
                            b.set_tooltip_text(Some(s));
                            b.set_sensitive(true)
                        }
                    });
                });
                bar.insert(&b, -1)
            }
            body.append(&bar)
        }
    })
}

/// Query only while this page is mapped. No device nodes, elevated helper,
/// session subscription or durable input identifiers in the settings client.
pub fn input(page: &gtk::Box) {
    let label = gtk::Label::builder()
        .wrap(true)
        .xalign(0.)
        .label("Native devices: checking…")
        .build();
    page.prepend(&label);
    page.append(&gtk::Label::new(Some("Haptic control: NOT AVAILABLE")));
    let busy = Rc::new(std::cell::Cell::new(false));
    let weak = label.downgrade();
    let update = Rc::new(move || {
        let Some(label) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if label.is_mapped() && !busy.replace(true) {
            let weak = label.downgrade();
            let busy = busy.clone();
            glib::spawn_future_local(async move {
                let text = gtk::gio::spawn_blocking(|| {
                    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
                    let display = std::env::var("WAYLAND_DISPLAY").ok()?;
                    aurora_core::session_query::query(
                        std::path::Path::new(&dir),
                        &display,
                        aurora_core::session_query::Request::Input,
                    )
                    .ok()
                })
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| "Native devices: NOT AVAILABLE".into());
                busy.set(false);
                if let Some(label) = weak.upgrade() {
                    label.set_text(&text);
                }
            });
        }
        glib::ControlFlow::Continue
    });
    let immediate = update.clone();
    label.connect_map(move |_| {
        let _ = immediate();
    });
    glib::timeout_add_seconds_local(4, move || update());
}

/// Toolkit modifier state, not a claim about physical lock LEDs.
pub fn locks(page: &gtk::Box) {
    let label = gtk::Label::builder().xalign(0.).build();
    page.prepend(&label);
    let weak = label.downgrade();
    let refresh = Rc::new(move || {
        let Some(label) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if label.is_mapped() {
            let keyboard = label.display().default_seat().and_then(|s| s.keyboard());
            let state = keyboard.map_or_else(
                || "Lock state: NOT AVAILABLE".into(),
                |k| {
                    let on = |b| if b { "on" } else { "off" };
                    format!(
                        "Lock state: Caps {} · Num {} · Scroll {}",
                        on(k.is_caps_locked()),
                        on(k.is_num_locked()),
                        on(k.is_scroll_locked())
                    )
                },
            );
            label.set_text(&state);
        }
        glib::ControlFlow::Continue
    });
    let immediate = refresh.clone();
    label.connect_map(move |_| {
        let _ = immediate();
    });
    glib::timeout_add_seconds_local(2, move || refresh());
}

/// Probe only on demand; Keyboard's existing UPower controls are the live
/// keyboard-light test. Never call PlayPause as part of probing a player.
pub fn hotkey_test(page: &gtk::Box) {
    let probe = gtk::Button::with_label("Check laptop controls");
    let play = gtk::Button::with_label("Test media play/pause");
    let result = gtk::Label::new(None);
    result.set_wrap(true);
    play.set_sensitive(false);
    page.prepend(&result);
    page.prepend(&play);
    page.prepend(&probe);
    let status = result.clone();
    play.connect_clicked(move |b| {
        let b = b.clone();
        b.set_sensitive(false);
        let status = status.clone();
        glib::spawn_future_local(async move {
            let ok = gtk::gio::spawn_blocking(aurora_system_services::hotkeys::test_media)
                .await
                .unwrap_or(false);
            status.set_text(if ok {
                "Player acknowledged PlayPause"
            } else {
                "Media player: NOT AVAILABLE"
            });
            b.set_sensitive(ok);
        });
    });
    probe.connect_clicked(move |b| {
        let b = b.clone();
        b.set_sensitive(false);
        let play = play.clone();
        play.set_sensitive(false);
        let result = result.clone();
        glib::spawn_future_local(async move {
            let (screen, kbd, media) =
                gtk::gio::spawn_blocking(aurora_system_services::hotkeys::probe)
                    .await
                    .unwrap_or_default();
            result.set_text(&format!(
                "Screen: {} · Keyboard: {} · Media: {}",
                screen.as_deref().unwrap_or("NOT AVAILABLE"),
                kbd.as_deref().unwrap_or("NOT AVAILABLE"),
                if media {
                    "PlayPause supported"
                } else {
                    "NOT AVAILABLE"
                }
            ));
            play.set_sensitive(media);
            b.set_sensitive(true);
        });
    });
}
