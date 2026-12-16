//! VTE owns the PTY, emulation, child watch and terminal selection. Never log the buffer.
use gtk::{gio, glib};
use std::{
    env,
    path::{Path, PathBuf},
};
use vte4::prelude::*;
fn login_shell(user: &str, passwd: &str, env_shell: Option<String>) -> String {
    env_shell
        .filter(|v| Path::new(v).is_absolute())
        .or_else(|| {
            passwd.lines().find_map(|line| {
                let mut fields = line.split(':');
                (fields.next()? == user)
                    .then(|| fields.nth(5))
                    .flatten()
                    .filter(|p| Path::new(p).is_absolute())
                    .map(str::to_owned)
            })
        })
        .unwrap_or_else(|| "/bin/sh".into())
}
fn current(n: &gtk::Notebook) -> Option<vte4::Terminal> {
    n.nth_page(n.current_page())?
        .downcast::<vte4::Terminal>()
        .ok()
}
fn tab(n: &gtk::Notebook, cwd: PathBuf) {
    if n.n_pages() >= 32 {
        return;
    }
    let term = vte4::Terminal::new();
    term.set_scrollback_lines(10000);
    term.set_scroll_on_keystroke(true);
    let label = gtk::Label::new(Some("Shell"));
    let i = n.append_page(&term, Some(&label));
    n.set_current_page(Some(i));
    let pages = n.downgrade();
    let target = term.downgrade();
    aurora_ui::item_menu(
        &label,
        &[("switch", "Switch to tab"), ("close", "Close tab")],
        move |a| {
            if let (Some(n), Some(t)) = (pages.upgrade(), target.upgrade()) {
                if let Some(i) = n.page_num(&t) {
                    if a == "close" {
                        n.remove_page(Some(i));
                    } else {
                        n.set_current_page(Some(i));
                    }
                }
            }
        },
    );
    let content = gio::Menu::new();
    for (name, key) in [
        ("Copy", "win.copy"),
        ("Paste", "win.paste"),
        ("Larger text", "win.larger"),
        ("Smaller text", "win.smaller"),
    ] {
        content.append(Some(name), Some(key));
    }
    aurora_ui::context_menu(&term, &content);
    term.grab_focus();
    let status = label.clone();
    term.connect_child_exited(move |_, code| {
        use std::os::unix::process::ExitStatusExt;
        let result = std::process::ExitStatus::from_raw(code);
        status.set_text(&format!("Exited ({result})"))
    });
    spawn(&term, label, cwd);
}
fn spawn(term: &vte4::Terminal, label: gtk::Label, cwd: PathBuf) {
    label.set_text("Shell");
    let weak = term.downgrade();
    glib::spawn_future_local(async move {
        let shell = gio::spawn_blocking(|| {
            login_shell(
                &glib::user_name().to_string_lossy(),
                &std::fs::read_to_string("/etc/passwd").unwrap_or_default(),
                env::var("SHELL").ok(),
            )
        })
        .await
        .unwrap_or_else(|_| "/bin/sh".into());
        let Some(t) = weak.upgrade() else { return };
        if t.parent().is_none() {
            return;
        }
        let arg0 = format!(
            "-{}",
            Path::new(&shell)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        );
        let shellenv = format!("SHELL={shell}");
        t.spawn_async(
            vte4::PtyFlags::DEFAULT,
            cwd.to_str(),
            &[&shell, &arg0],
            &["TERM=xterm-256color", "COLORTERM=truecolor", &shellenv],
            glib::SpawnFlags::FILE_AND_ARGV_ZERO,
            || {},
            10000,
            gio::Cancellable::NONE,
            move |r| {
                if let Err(e) = r {
                    label.set_text(&format!("Shell unavailable: {e}"))
                }
            },
        );
    });
}
fn main() -> glib::ExitCode {
    let app = aurora_ui::application("org.aurora.Terminal", gio::ApplicationFlags::empty());
    app.connect_activate(|app| {
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        let (w, body, header) = aurora_ui::app_window(app, "Aurora Terminal");
        let n = gtk::Notebook::new();
        n.set_scrollable(true);
        n.set_vexpand(true);
        body.append(&n);
        let menu = gio::Menu::new();
        for (name, text, keys) in [
            ("new", "New tab", vec!["<Control><Shift>t"]),
            ("close", "Close tab", vec!["<Control><Shift>w"]),
            ("restart", "Restart exited shell", vec!["<Control><Shift>r"]),
            ("copy", "Copy", vec!["<Control><Shift>c"]),
            ("paste", "Paste", vec!["<Control><Shift>v"]),
            ("larger", "Larger text", vec!["<Control>plus"]),
            ("smaller", "Smaller text", vec!["<Control>minus"]),
            ("compact-history", "Limit scrollback to 1,000 lines", vec![]),
            ("normal-history", "Limit scrollback to 10,000 lines", vec![]),
            ("next-match", "Next search match", vec!["F3"]),
            ("previous-match", "Previous search match", vec!["<Shift>F3"]),
        ] {
            let pages = n.clone();
            aurora_ui::action(&w, name, &keys, move || {
                let t = current(&pages);
                match name {
                    "new" => tab(
                        &pages,
                        t.as_ref()
                            .and_then(|t| t.current_directory_uri())
                            .and_then(|u| gio::File::for_uri(&u).path())
                            .unwrap_or_else(glib::home_dir),
                    ),
                    "restart" => {
                        if let Some(t) = t {
                            if let Some(l) = pages.tab_label(&t).and_downcast::<gtk::Label>() {
                                if l.text().starts_with("Exited (")
                                    || l.text().starts_with("Shell unavailable:")
                                {
                                    spawn(&t, l, glib::home_dir())
                                }
                            }
                        }
                    }
                    "close" => {
                        if pages.n_pages() > 0 {
                            pages.remove_page(pages.current_page());
                        }
                    }
                    "compact-history" | "normal-history" => {
                        if let Some(t) = t {
                            t.set_scrollback_lines(if name == "compact-history" {
                                1000
                            } else {
                                10000
                            });
                        }
                    }
                    "next-match" | "previous-match" => {
                        if let Some(t) = t {
                            if name == "next-match" {
                                t.search_find_next();
                            } else {
                                t.search_find_previous();
                            }
                            t.grab_focus();
                        }
                    }
                    "copy" => {
                        if let Some(t) = t {
                            t.copy_clipboard_format(vte4::Format::Text)
                        }
                    }
                    "paste" => {
                        if let Some(t) = t {
                            t.paste_clipboard()
                        }
                    }
                    _ => {
                        if let Some(t) = t {
                            t.set_font_scale(
                                (t.font_scale() + if name == "larger" { 0.1 } else { -0.1 })
                                    .clamp(0.5, 3.0),
                            )
                        }
                    }
                }
            });
            menu.append(Some(text), Some(&format!("win.{name}")));
            if matches!(name, "new" | "close") {
                let b = gtk::Button::with_label(text);
                b.set_action_name(Some(&format!("win.{name}")));
                header.pack_start(&b)
            }
        }
        header.pack_end(
            &gtk::MenuButton::builder()
                .label("Actions")
                .menu_model(&menu)
                .build(),
        );
        let search = gtk::SearchEntry::new();
        search.set_placeholder_text(Some("Find in terminal"));
        header.pack_end(&search);
        let pages = n.clone();
        search.connect_activate(move |s| {
            if let Some(t) = current(&pages) {
                if s.text().len() > 4096 {
                    return;
                }
                let pattern = glib::Regex::escape_string(s.text());
                if let Ok(re) = vte4::Regex::for_search(&pattern, 0x400) {
                    t.search_set_regex(Some(&re), 0);
                    t.search_set_wrap_around(true);
                    t.search_find_next();
                }
            }
        });
        let pages = n.clone();
        search.connect_stop_search(move |_| {
            if let Some(t) = current(&pages) {
                t.grab_focus();
            }
        });
        aurora_ui::action(&w, "find", &["<Control><Shift>f"], move || {
            search.grab_focus();
        });
        tab(&n, env::current_dir().unwrap_or_else(|_| glib::home_dir()));
        w.present();
    });
    app.run()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shell_selection() {
        assert_eq!(
            login_shell("u", "u:x:1:1::/home/u:/bin/zsh", Some("relative".into())),
            "/bin/zsh"
        );
        assert_eq!(login_shell("n", "", None), "/bin/sh");
    }
}
