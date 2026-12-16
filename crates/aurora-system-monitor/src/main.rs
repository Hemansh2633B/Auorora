mod profile;
mod sample;
mod table;
use gtk::{gio, glib, prelude::*};
use sample::{Prior, Proc};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    rc::Rc,
    time::Duration,
};
fn window(app: &gtk::Application) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    let (w, body, bar) = aurora_ui::app_window(app, "Aurora System Monitor");
    let pause = gtk::ToggleButton::with_label("Pause");
    bar.pack_start(&pause);
    let interval = gtk::SpinButton::with_range(1., 30., 1.);
    interval.set_value(2.);
    interval.set_tooltip_text(Some("Refresh interval in seconds"));
    bar.pack_end(&interval);
    let summary = gtk::Label::new(Some("Collecting system metrics…"));
    summary.set_wrap(true);
    body.append(&summary);
    let graph = gtk::DrawingArea::builder()
        .height_request(90)
        .hexpand(true)
        .build();
    graph.set_tooltip_text(Some(
        "CPU (blue), memory (orange), swap (purple), network activity (green, relative to peak)",
    ));
    let history = Rc::new(RefCell::new(VecDeque::<[Option<f64>; 4]>::new()));
    let h = history.clone();
    graph.set_draw_func(move |_, cr, w, height| {
        let _measure = profile::Scope::new("chart");
        let h = h.borrow();
        for (i, (r, g, b)) in [
            (0.20, 0.55, 0.95),
            (0.92, 0.58, 0.16),
            (0.72, 0.40, 0.80),
            (0.25, 0.70, 0.40),
        ]
        .into_iter()
        .enumerate()
        {
            cr.set_source_rgb(r, g, b);
            cr.set_line_width(2.);
            cr.set_dash(
                match i {
                    1 => &[6., 2.][..],
                    2 => &[2., 2.][..],
                    3 => &[8., 2., 2., 2.][..],
                    _ => &[],
                },
                0.,
            );
            let max = if i == 3 {
                h.iter().filter_map(|p| p[i]).fold(1., f64::max)
            } else {
                100.
            };
            let mut drawing = false;
            for (j, p) in h.iter().enumerate() {
                if let Some(v) = p[i] {
                    let x = j as f64 * w as f64 / h.len().saturating_sub(1).max(1) as f64;
                    let y = height as f64 * (1. - (v / max).clamp(0., 1.));
                    if drawing {
                        cr.line_to(x, y)
                    } else {
                        cr.move_to(x, y);
                        drawing = true
                    }
                } else {
                    drawing = false
                }
            }
            let _ = cr.stroke();
        }
    });
    body.append(&gtk::Label::new(Some(
        "History · CPU (solid)   Memory (dashed)   Swap (dotted)   Network (relative)",
    )));
    graph.set_focusable(true);
    let toggle = pause.downgrade();
    aurora_ui::item_menu(
        &graph,
        &[("pause", "Pause or resume sampling")],
        move |_| {
            if let Some(b) = toggle.upgrade() {
                b.set_active(!b.is_active());
            }
        },
    );
    body.append(&graph);
    let cores = gtk::Label::new(None);
    cores.set_wrap(true);
    let expand = gtk::Expander::builder()
        .label("Per-core CPU")
        .child(&cores)
        .build();
    body.append(&expand);
    let tools = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    body.append(&tools);
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Filter process name or PID"));
    tools.append(&search);
    let filter = search.clone();
    aurora_ui::action(&w, "filter", &["<Control>f"], move || {
        filter.grab_focus();
    });
    let order = gtk::ComboBoxText::new();
    for s in ["CPU", "Memory", "PID", "Name"] {
        order.append_text(s)
    }
    order.set_active(Some(0));
    tools.append(&order);
    let mine = gtk::CheckButton::with_label("My processes");
    tools.append(&mine);
    let list = gtk::ListBox::new();
    body.append(
        &gtk::ScrolledWindow::builder()
            .vexpand(true)
            .child(&list)
            .build(),
    );
    let notice = gtk::Label::new(None);
    notice.set_wrap(true);
    body.append(&notice);
    let rows = Rc::new(RefCell::new(Vec::<Proc>::new()));
    let detail = gtk::Button::with_label("Details");
    tools.append(&detail);
    let (targets, table, label) = (rows.clone(), list.clone(), notice.clone());
    detail.connect_clicked(move |_| {
        if let Some(p) = table
            .selected_row()
            .and_then(|r| targets.borrow().get(r.index() as usize).cloned())
        {
            label.set_text(&format!(
                "{} · PID {} · UID {} · state {} · start {:.1} s after boot · RSS {} KiB",
                p.name,
                p.pid,
                p.uid,
                p.state,
                p.start as f64 / rustix::param::clock_ticks_per_second() as f64,
                p.rss / 1024
            ));
        }
    });
    for (title, force) in [("Terminate", false), ("Force terminate", true)] {
        let b = gtk::Button::with_label(title);
        tools.append(&b);
        let (list, rows, weak, note) = (list.clone(), rows.clone(), w.downgrade(), notice.clone());
        b.connect_clicked(move |_| {
            let Some(p) = list
                .selected_row()
                .and_then(|r| rows.borrow().get(r.index() as usize).cloned())
            else {
                return;
            };
            if p.uid != rustix::process::getuid().as_raw() {
                note.set_text("Process belongs to another user");
                return;
            }
            let Some(w) = weak.upgrade() else { return };
            let note = note.clone();
            glib::spawn_future_local(async move {
                for step in 0..if force { 2 } else { 1 } {
                    let ok = aurora_ui::confirm(
                        &w,
                        &format!("{title} {} (PID {})?", p.name, p.pid),
                        if step == 1 {
                            "SIGKILL cannot be handled by the application."
                        } else {
                            "Unsaved work may be lost."
                        },
                        title,
                    )
                    .await;
                    if !ok {
                        return;
                    }
                }
                match gio::spawn_blocking(move || sample::signal(&p, force)).await {
                    Ok(Ok(())) => note.set_text("Signal sent"),
                    Ok(Err(e)) => note.set_text(&e),
                    Err(_) => note.set_text("Signal worker failed"),
                }
            });
        });
    }
    let table = table::Table::new(list, rows, search, order, mine);
    let (wake, changed) = async_channel::bounded(1);
    let epoch = Rc::new(Cell::new(0_u64));
    let toggle_epoch = epoch.clone();
    let toggle_wake = wake.clone();
    pause.connect_toggled(move |_| {
        toggle_epoch.set(toggle_epoch.get().wrapping_add(1));
        let _ = toggle_wake.try_send(());
    });
    interval.connect_value_changed(move |_| {
        let _ = wake.try_send(());
    });
    let sampler = glib::spawn_future_local(async move {
        let mut prior = Prior::default();
        loop {
            let _ = changed.try_recv();
            if pause.is_active() {
                prior = Prior::default();
                if changed.recv().await.is_err() {
                    break;
                }
                continue;
            }
            let sampled_epoch = epoch.get();
            {
                let prev = std::mem::take(&mut prior);
                let Ok(s) = gio::spawn_blocking(move || sample::collect(prev)).await else {
                    break;
                };
                if pause.is_active() || epoch.get() != sampled_epoch {
                    prior = Prior::default();
                    continue;
                }
                prior = s.prior;
                summary.set_text(&s.summary);
                cores.set_text(&s.cores);
                {
                    let mut h = history.borrow_mut();
                    if h.len() == 120 {
                        h.pop_front();
                    }
                    h.push_back([s.cpu, s.mem, s.swap, s.network.map(|(r, t)| r + t)]);
                }
                graph.queue_draw();
                table.replace(s.processes);
            }
            futures_lite::future::race(
                glib::timeout_future(Duration::from_secs(interval.value_as_int() as u64)),
                async {
                    let _ = changed.recv().await;
                },
            )
            .await;
            if epoch.get() != sampled_epoch {
                prior = Prior::default();
            }
        }
    });
    w.connect_destroy(move |_| sampler.abort());
    w.present();
}
fn main() -> glib::ExitCode {
    let app = aurora_ui::application("org.aurora.SystemMonitor", gio::ApplicationFlags::empty());
    app.connect_activate(window);
    app.run()
}
