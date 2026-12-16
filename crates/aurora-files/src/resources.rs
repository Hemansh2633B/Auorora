//! Read-only GIO resource windows. Never feed a non-native URI or a GVfs
//! FUSE projection into the local FD-based mutation or transfer engine.
use gtk::{gio, glib, prelude::*};
use std::{cell::RefCell, rc::Rc, time::Duration};

fn scheme(uri: &str) -> Option<String> {
    if uri.len() > 4096 || uri.chars().any(char::is_control) {
        return None;
    }
    let u = glib::Uri::parse(uri, glib::UriFlags::NONE).ok()?;
    if u.userinfo().is_some() || u.query().is_some() || u.fragment().is_some() {
        return None;
    }
    match u.scheme().as_str() {
        "sftp" | "dav" | "davs" | "smb" if u.host().is_some_and(|h| !h.is_empty()) => {
            Some(u.scheme().into())
        }
        "recent" | "network" if u.host().map_or(true, |h| h.is_empty()) => Some(u.scheme().into()),
        _ => None,
    }
}
const LIMIT: usize = 256;
async fn listing(
    root: &gio::File,
) -> Result<(Vec<(String, gio::File, gio::FileType)>, bool), glib::Error> {
    let en = root
        .enumerate_children_future(
            "standard::name,standard::display-name,standard::type,standard::is-symlink",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            glib::Priority::DEFAULT,
        )
        .await?;
    let mut entries = Vec::new();
    loop {
        let batch = en.next_files_future(32, glib::Priority::DEFAULT).await?;
        if batch.is_empty() {
            return Ok((entries, false));
        }
        for i in batch {
            if entries.len() == LIMIT {
                return Ok((entries, true));
            }
            let kind = if i.is_symlink() {
                gio::FileType::SymbolicLink
            } else {
                i.file_type()
            };
            entries.push((i.display_name().into(), en.child(&i), kind));
        }
    }
}
struct Browser {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    list: gtk::ListBox,
    note: gtk::Label,
    current: RefCell<gio::File>,
    task: RefCell<Option<glib::JoinHandle<()>>>,
    connect: gtk::Button,
}
impl Browser {
    fn cancel(&self) {
        if let Some(t) = self.task.take() {
            t.abort();
        }
    }
    fn load(self: &Rc<Self>, mount: bool) {
        self.cancel();
        while let Some(r) = self.list.row_at_index(0) {
            self.list.remove(&r);
        }
        self.connect.set_visible(false);
        let file = self.current.borrow().clone();
        let Some(protocol) = scheme(&file.uri()) else {
            self.note
                .set_text("Unsupported address or embedded credentials");
            return;
        };
        if !gio::Vfs::default()
            .supported_uri_schemes()
            .iter()
            .any(|s| s.as_str() == protocol)
        {
            self.note
                .set_text("No installed GIO provider for this address");
            return;
        }
        self.note.set_text("Contacting resource provider…");
        let weak = Rc::downgrade(self);
        let op = gtk::MountOperation::new(self.window.upgrade().as_ref());
        self.task.replace(Some(glib::spawn_future_local(async move {
            let result = glib::future_with_timeout(
                Duration::from_secs(if mount { 90 } else { 15 }),
                async {
                    if mount {
                        if let Err(e) = file
                            .mount_enclosing_volume_future(gio::MountMountFlags::NONE, Some(&op))
                            .await
                        {
                            if !e.matches(gio::IOErrorEnum::AlreadyMounted) {
                                return Err(e);
                            }
                        }
                    }
                    listing(&file).await
                },
            )
            .await;
            let Some(view) = weak.upgrade() else { return };
            match result {
                Ok(Ok((rows, capped))) => {
                    view.note.set_text(&format!(
                        "{} entries · read only{}",
                        rows.len(),
                        if capped { " · limit reached" } else { "" }
                    ));
                    for (name, child, kind) in rows {
                        let button = gtk::Button::with_label(&name);
                        // Unknown types, shortcuts, symlinks and regular files are
                        // displayed only. Never follow provider-supplied redirects.
                        let navigable = kind == gio::FileType::Directory
                            && scheme(&child.uri()).as_deref() == Some(protocol.as_str())
                            && child.parent().is_some_and(|p| p.equal(&file));
                        button.set_sensitive(navigable);
                        let weak = Rc::downgrade(&view);
                        button.connect_clicked(move |_| {
                            if let Some(v) = weak.upgrade() {
                                v.current.replace(child.clone());
                                v.load(false);
                            }
                        });
                        view.list.append(&button);
                    }
                }
                Ok(Err(e)) if e.matches(gio::IOErrorEnum::NotMounted) => {
                    view.note
                        .set_text("Not connected. Connect using the installed provider?");
                    view.connect.set_visible(true);
                }
                Ok(Err(e)) if e.matches(gio::IOErrorEnum::PermissionDenied) => {
                    view.note.set_text("Provider denied access")
                }
                Ok(Err(e)) if e.matches(gio::IOErrorEnum::Cancelled) => {
                    view.note.set_text("Connection cancelled")
                }
                Ok(Err(_)) => view
                    .note
                    .set_text("Provider unavailable or directory cannot be listed"),
                Err(_) => view.note.set_text("Provider timed out; refresh to retry"),
            }
        })));
    }
}
pub(super) fn open(app: &gtk::Application, file: gio::File, from_user: bool) {
    if app.windows().len() >= 16 {
        return;
    }
    let (w, body, header) = aurora_ui::app_window(app, "Browse resource");
    let list = gtk::ListBox::new();
    let note = gtk::Label::new(None);
    note.set_wrap(true);
    body.append(&note);
    body.append(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .build(),
    );
    let connect = gtk::Button::with_label("Connect…");
    connect.set_visible(false);
    header.pack_end(&connect);
    let view = Rc::new(Browser {
        window: w.downgrade(),
        list,
        note,
        current: RefCell::new(file),
        task: Default::default(),
        connect: connect.clone(),
    });
    for (title, which) in [("Browse", 0), ("Parent", 1), ("Cancel", 2)] {
        let b = gtk::Button::with_label(title);
        header.pack_start(&b);
        let weak = Rc::downgrade(&view);
        b.connect_clicked(move |_| {
            if let Some(v) = weak.upgrade() {
                match which {
                    0 => v.load(false),
                    1 => {
                        let parent = v.current.borrow().parent();
                        if let Some(p) = parent.filter(|p| scheme(&p.uri()).is_some()) {
                            v.current.replace(p);
                            v.load(false);
                        }
                    }
                    _ => {
                        v.cancel();
                        v.note.set_text("Stopped");
                    }
                }
            }
        });
    }
    let weak = Rc::downgrade(&view);
    connect.connect_clicked(move |_| {
        if let Some(v) = weak.upgrade() {
            v.load(true);
        }
    });
    let address = view.current.borrow().uri();
    if scheme(&address).is_some() {
        if let Ok(uri) = glib::Uri::parse(&address, glib::UriFlags::NONE) {
            body.prepend(&gtk::Label::new(Some(&format!(
                "{} · {}",
                uri.scheme(),
                uri.host().as_deref().unwrap_or("virtual resource")
            ))));
        }
    }
    if from_user {
        view.load(false);
    } else {
        view.note
            .set_text("External resource requested. Choose Browse to contact its provider.");
    }
    w.connect_close_request(move |_| {
        view.cancel();
        glib::Propagation::Proceed
    });
    w.present();
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "run via tests/compat/gvfs-dav.py with a private session bus and distro gvfs-backends"]
    fn loopback_dav() {
        let port: u16 = std::env::var("AURORA_DAV_FIXTURE_PORT")
            .unwrap()
            .parse()
            .unwrap();
        let dir = gio::File::for_uri(&format!("dav://127.0.0.1:{port}/"));
        assert!(!dir.is_native());
        let ctx = glib::MainContext::new();
        ctx.with_thread_default(|| {
            ctx.block_on(async {
                dir.mount_enclosing_volume_future(
                    gio::MountMountFlags::NONE,
                    None::<&gio::MountOperation>,
                )
                .await
                .unwrap();
                let (rows, capped) = listing(&dir).await.unwrap();
                assert!(!capped);
                assert_eq!(rows.len(), 1);
                assert_eq!(rows[0].0, "fixture.txt");
                assert_eq!(rows[0].2, gio::FileType::Regular);
            })
        })
        .unwrap();
    }
    #[test]
    fn provider_policy() {
        for good in [
            "sftp://server/path",
            "davs://server:443/a",
            "smb://server/share",
            "recent:///",
            "network:///",
        ] {
            assert!(scheme(good).is_some());
        }
        for bad in [
            "sftp://a:b@server/path",
            "dav:///x",
            "file:///tmp/x",
            "https://server",
            "sftp://server/x?key=secret",
            "dav://server/#fragment",
            "recent://server/",
        ] {
            assert!(scheme(bad).is_none());
        }
    }
    #[test]
    fn bounded_directory_without_link_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::os::unix::fs::symlink("/absent", root.join("link")).unwrap();
        let ctx = glib::MainContext::new();
        ctx.with_thread_default(|| {
            ctx.block_on(async {
                let f = gio::File::for_path(root);
                let (rows, cap) = listing(&f).await.unwrap();
                assert!(!cap);
                assert_eq!(rows[0].2, gio::FileType::SymbolicLink);
                for i in 0..LIMIT {
                    std::fs::write(root.join(i.to_string()), []).unwrap();
                }
                let (rows, cap) = listing(&f).await.unwrap();
                assert_eq!(rows.len(), LIMIT);
                assert!(cap);
            })
        })
        .unwrap();
    }
}
