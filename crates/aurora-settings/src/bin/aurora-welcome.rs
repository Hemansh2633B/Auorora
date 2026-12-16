//! Optional, versioned introduction; never writes a profile on the user's behalf.
use gtk::{gio, glib, prelude::*};
use std::{cell::Cell, path::PathBuf, rc::Rc};
fn marker() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local/state"))
        .join("aurora/welcome-0.9.done")
}
fn finish() -> std::io::Result<()> {
    let path = marker();
    std::fs::create_dir_all(path.parent().unwrap())?;
    match std::fs::File::create_new(path) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}
fn main() -> glib::ExitCode {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--first-run"))
        && marker().exists()
    {
        return glib::ExitCode::SUCCESS;
    }
    let app = aurora_ui::application("org.aurora.Welcome", gio::ApplicationFlags::empty());
    app.connect_activate(activate);
    app.run_with_args(&["aurora-welcome"])
}
fn activate(app: &gtk::Application) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    let (w, body, _) = aurora_ui::app_window(app, "Welcome to Aurora");
    w.set_default_size(560, 320);
    body.set_margin_top(16);
    body.set_margin_bottom(16);
    let config = aurora_core::config::Config::load(None);
    let path = config
        .as_ref()
        .ok()
        .and_then(|c| aurora_ui::desktop_dir::location(&c.shell.desktop_directory).ok())
        .map_or_else(|| "Not configured".into(), |p| p.display().to_string());
    let pages=["Choose your desktop\n\nIn Settings → Appearance, pick a landscape or your own photo, choose a color palette, then select Save profile. Change the desktop shell for your next login here, too. This guide does not change your profile.".into(),format!("Your desktop folder\n\n{path}\n\nThe GTK desktop shows files from this folder. Change it in Appearance. Use Files for transfers and trash."),"Find your way\n\nWith the default shortcuts, Super+D opens the launcher, Alt+Tab switches tasks and Super+1 through Super+9 switch workspaces. Settings → Keyboard lists your bindings.".into(),"Recovery\n\nIf the experimental session fails, select your usual desktop at login. You can relaunch this guide from the application launcher.".into()];
    let text = gtk::Label::builder()
        .wrap(true)
        .xalign(0.)
        .vexpand(true)
        .label(pages[0].as_str())
        .build();
    body.append(&text);
    let settings = gtk::Button::with_label("Open Settings");
    let note = gtk::Label::new(None);
    let err = note.clone();
    settings.connect_clicked(move |_| {
        if !gio::DesktopAppInfo::new("aurora-settings.desktop")
            .is_some_and(|a| a.launch(&[], None::<&gio::AppLaunchContext>).is_ok())
        {
            err.set_text("Settings is unavailable");
        }
    });
    body.append(&settings);
    let layouts = gtk::Button::with_label("Customize panels");
    let err = note.clone();
    layouts.connect_clicked(move |_| {
        if let Some(app) = gio::DesktopAppInfo::new("aurora-settings.desktop") {
            app.launch_action("Panels", None::<&gio::AppLaunchContext>)
        } else {
            err.set_text("Settings is unavailable");
        }
    });
    body.append(&layouts);
    body.append(&note);
    let nav = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    body.append(&nav);
    let back = gtk::Button::with_label("Back");
    back.set_sensitive(false);
    let next = gtk::Button::with_label("Next");
    let skip = gtk::Button::with_label("Skip guide");
    for b in [&back, &next, &skip] {
        nav.append(b);
    }
    let index = Rc::new(Cell::new(0usize));
    let pages = Rc::new(pages);
    for (b, step) in [(&back, -1), (&next, 1), (&skip, 0)] {
        let (index, pages, text, next, back, note, w) = (
            index.clone(),
            pages.clone(),
            text.clone(),
            next.downgrade(),
            back.downgrade(),
            note.clone(),
            w.downgrade(),
        );
        b.connect_clicked(move |_| {
            let i = index.get();
            if step == 0 || step == 1 && i + 1 == pages.len() {
                match finish() {
                    Ok(()) => {
                        if let Some(w) = w.upgrade() {
                            w.close()
                        }
                    }
                    Err(_) => {
                        note.set_text("Could not save completion. Close the guide to continue.")
                    }
                };
                return;
            }
            let i = i.saturating_add_signed(step);
            index.set(i);
            text.set_text(&pages[i]);
            if let Some(next) = next.upgrade() {
                next.set_label(if i + 1 == pages.len() {
                    "Finish"
                } else {
                    "Next"
                });
            }
            if let Some(back) = back.upgrade() {
                back.set_sensitive(i != 0);
            }
        });
    }
    w.present();
}
