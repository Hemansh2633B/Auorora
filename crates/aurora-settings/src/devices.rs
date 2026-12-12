use aurora_system_services::{watch, Service, Watch};
use gtk::{glib, prelude::*};
pub fn attach(window: &gtk::Window, page: &gtk::Box, service: Service) -> Watch {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.append(&body);
    let note = gtk::Label::builder()
        .wrap(true)
        .xalign(0.)
        .label("Looking for service…")
        .build();
    page.append(&note);
    let parent = window.downgrade();
    watch(service, move |result, permit| {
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
