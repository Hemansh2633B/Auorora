//! On-demand player controls. No idle position polling or track history.
use aurora_system_services::players::{self, Transport};
use gtk::{gio, glib, prelude::*};
use std::{cell::RefCell, rc::Rc, time::Duration};
pub fn button() -> gtk::MenuButton {
    let b = gtk::MenuButton::builder().label("Media players").build();
    let pop = gtk::Popover::new();
    let task = Rc::new(RefCell::new(None::<glib::JoinHandle<()>>));
    let active = task.clone();
    pop.connect_map(move |popup| {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 3);
        popup.set_child(Some(&body));
        let note = gtk::Label::new(Some("Looking for media players…"));
        body.append(&note);
        active.replace(Some(glib::spawn_future_local(async move {
            let result = glib::future_with_timeout(Duration::from_secs(4), async {
                let bus = gio::bus_get_future(gio::BusType::Session).await.ok()?;
                let rows = players::list(&bus).await?;
                Some((bus, rows))
            })
            .await;
            let Ok(Some((bus, rows))) = result else {
                note.set_text("Player service unavailable");
                return;
            };
            note.set_text(if rows.is_empty() {
                "No active media players"
            } else {
                "Available player controls"
            });
            for p in rows {
                let label = p.name.trim_start_matches("org.mpris.MediaPlayer2.");
                let status = gtk::Label::new(Some(&format!("{label} · {}", p.status)));
                body.append(&status);
                let bar = gtk::Box::new(gtk::Orientation::Horizontal, 2);
                body.append(&bar);
                for (name, t) in [
                    ("Previous", Transport::Previous),
                    ("Play / pause", Transport::Toggle),
                    ("Next", Transport::Next),
                    ("Stop", Transport::Stop),
                ] {
                    let key = gtk::Button::with_label(name);
                    key.set_sensitive(p.controls.contains(&t));
                    let (bus, p, status) = (bus.clone(), p.clone(), status.clone());
                    let group = bar.downgrade();
                    key.connect_clicked(move |_| {
                        let Some(group) = group.upgrade() else { return };
                        group.set_sensitive(false);
                        let (bus, p, status) = (bus.clone(), p.clone(), status.clone());
                        glib::spawn_future_local(async move {
                            let sent = players::control(&bus, &p, t).await;
                            status.set_text(if sent {
                                "Control delivered · reopen for current state"
                            } else {
                                "Player changed or declined control"
                            });
                            group.set_sensitive(sent);
                        });
                    });
                    bar.append(&key);
                }
            }
        })));
    });
    pop.connect_unmap(move |_| {
        if let Some(t) = task.take() {
            t.abort();
        }
    });
    b.set_popover(Some(&pop));
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Xvfb and two independent MPRIS owners"]
    fn stale_row() {
        fn wait<T>(mut f: impl FnMut() -> Option<T>) -> T {
            let end = std::time::Instant::now() + Duration::from_secs(6);
            loop {
                while glib::MainContext::default().iteration(false) {}
                if let Some(v) = f() {
                    return v;
                }
                assert!(
                    std::time::Instant::now() < end,
                    "player widget did not converge"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        gtk::init().unwrap();
        let w = gtk::Window::new();
        let menu = button();
        w.set_child(Some(&menu));
        w.present();
        menu.popup();
        let popup = menu.popover().unwrap();
        let (status, prev, toggle) = wait(|| {
            let status = popup
                .child()?
                .first_child()?
                .next_sibling()?
                .downcast::<gtk::Label>()
                .ok()?;
            let prev = status
                .next_sibling()?
                .first_child()?
                .downcast::<gtk::Button>()
                .ok()?;
            let toggle = prev.next_sibling()?.downcast::<gtk::Button>().ok()?;
            Some((status, prev, toggle))
        });
        assert_eq!(status.text(), "fixture · Playing");
        assert!(!prev.is_sensitive());
        assert!(toggle.is_sensitive());
        toggle.emit_clicked();
        wait(|| status.text().starts_with("Control delivered").then_some(()));
        // The first provider transferred the public name before replying.
        // Reusing its visible row must not send anything to the replacement.
        toggle.emit_clicked();
        wait(|| status.text().starts_with("Player changed").then_some(()));
        assert!(!toggle.is_sensitive());
        w.close();
    }
}
