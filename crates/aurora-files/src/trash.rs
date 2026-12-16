//! A dedicated view: trash URIs are never treated as ordinary local paths.
use gtk::{gio, glib, prelude::*};
use std::{cell::RefCell, rc::Rc};
const LIMIT: usize = 256;
async fn snapshot() -> Result<(Vec<(gio::File, String)>, bool), glib::Error> {
    let root = gio::File::for_uri("trash:///");
    let it = root
        .enumerate_children_future(
            "standard::name,standard::display-name",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            glib::Priority::DEFAULT_IDLE,
        )
        .await?;
    let mut rows = Vec::new();
    loop {
        let batch = it
            .next_files_future(32, glib::Priority::DEFAULT_IDLE)
            .await?;
        if batch.is_empty() {
            return Ok((rows, false));
        }
        for info in batch {
            if rows.len() == LIMIT {
                return Ok((rows, true));
            }
            rows.push((it.child(&info), info.display_name().to_string()));
        }
    }
}
pub(super) fn open(app: &gtk::Application) {
    if let Some(w) = app
        .windows()
        .into_iter()
        .find(|w| w.widget_name() == "aurora-trash-view")
    {
        w.present();
        return;
    }
    if app.windows().len() >= 16 {
        return;
    }
    let (w, body, header) = aurora_ui::app_window(app, "Trash");
    w.set_widget_name("aurora-trash-view");
    let refresh = gtk::Button::with_label("Refresh trash");
    header.pack_start(&refresh);
    let empty = gtk::Button::with_label("Empty trash…");
    header.pack_end(&empty);
    let list = gtk::ListBox::new();
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .build(),
    );
    let note = gtk::Label::new(None);
    note.set_wrap(true);
    body.append(&note);
    let entries = Rc::new(RefCell::new(Vec::new()));
    let targets = entries.clone();
    let purge = empty.clone();
    let status = note.clone();
    refresh.connect_clicked(move |b| {
        b.set_sensitive(false);
        purge.set_sensitive(false);
        targets.borrow_mut().clear();
        while let Some(r) = list.row_at_index(0) {
            list.remove(&r);
        }
        status.set_text("Reading trash…");
        let (b, purge, list, status, targets) = (
            b.clone(),
            purge.clone(),
            list.clone(),
            status.clone(),
            targets.clone(),
        );
        glib::spawn_future_local(async move {
            match snapshot().await {
                Ok((items, capped)) => {
                    let n = items.len();
                    for (file, name) in items {
                        let label = gtk::Label::new(Some(&name));
                        label.set_xalign(0.);
                        list.append(&label);
                        targets.borrow_mut().push(file);
                    }
                    purge.set_sensitive(n > 0 && !capped);
                    status.set_text(&if capped {
                        format!("Showing the first {LIMIT} items; emptying disabled")
                    } else if n == 0 {
                        "Trash is empty".into()
                    } else {
                        format!("{n} items in trash")
                    });
                }
                Err(e) => status.set_text(&format!("Trash provider unavailable: {e}")),
            }
            b.set_sensitive(true);
        });
    });
    let window = w.downgrade();
    let reload = refresh.downgrade();
    empty.connect_clicked(move |button| {
        let (Some(w), Some(reload)) = (window.upgrade(), reload.upgrade()) else {
            return;
        };
        let targets = entries.borrow().clone();
        if targets.is_empty() {
            return;
        }
        let (button, note) = (button.clone(), note.clone());
        reload.set_sensitive(false);
        button.set_sensitive(false);
        glib::spawn_future_local(async move {
            if aurora_ui::confirm(
                &w,
                "Permanently delete the listed trash items?",
                &format!("{} listed items. This cannot be undone.", targets.len()),
                "Delete permanently",
            )
            .await
            {
                for file in targets {
                    if let Err(e) = file.delete_future(glib::Priority::DEFAULT).await {
                        note.set_text(&format!(
                            "Could not finish emptying trash: {e}. Refresh before retrying."
                        ));
                        reload.set_sensitive(true);
                        return;
                    }
                }
                reload.set_sensitive(true);
                reload.emit_clicked();
            } else {
                reload.set_sensitive(true);
                button.set_sensitive(true);
            }
        });
    });
    w.present();
    refresh.emit_clicked();
}
