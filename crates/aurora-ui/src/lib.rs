//! Shared GTK-main-context subscriptions. Never observe or mutate a login's profile directly.
use aurora_core::config::Config;
use gtk::{gio, prelude::*};
use std::{cell::RefCell, rc::Rc};
const IFACE: &str = "org.aurora.Settings1";
const PATH: &str = "/org/aurora/Settings1";
struct State {
    signal: Option<(gio::DBusConnection, gio::SignalSubscriptionId)>,
    read: Option<gio::Cancellable>,
}
impl State {
    fn invalidate(&mut self) {
        if let Some(c) = self.read.take() {
            c.cancel()
        }
        if let Some((bus, sub)) = self.signal.take() {
            bus.signal_unsubscribe(sub)
        }
    }
}
#[derive(Clone)]
pub struct Snapshot {
    pub bus: gio::DBusConnection,
    pub owner: String,
    pub revision: String,
    pub text: String,
    pub valid: bool,
}
type Update = Rc<dyn Fn(Option<Snapshot>)>;
fn read(bus: &gio::DBusConnection, owner: &str, state: &Rc<RefCell<State>>, update: &Update) {
    let cancel = gio::Cancellable::new();
    if let Some(old) = state.borrow_mut().read.replace(cancel.clone()) {
        old.cancel()
    }
    let guard = cancel.clone();
    let callback = update.clone();
    let source = bus.clone();
    let sender = owner.to_string();
    bus.call(
        Some(owner),
        PATH,
        IFACE,
        "Read",
        None,
        None,
        gio::DBusCallFlags::NO_AUTO_START,
        4000,
        Some(&cancel),
        move |reply| {
            if !guard.is_cancelled() {
                callback(
                    reply
                        .ok()
                        .and_then(|v| v.get::<(String, String, bool)>())
                        .filter(|(_, s, _)| s.len() <= 65536)
                        .map(|(revision, text, valid)| Snapshot {
                            bus: source,
                            owner: sender,
                            revision,
                            text,
                            valid,
                        }),
                )
            }
        },
    )
}
pub struct ProfileWatch {
    stop: Option<Box<dyn FnOnce()>>,
}
impl Drop for ProfileWatch {
    fn drop(&mut self) {
        if let Some(f) = self.stop.take() {
            f()
        }
    }
}
pub fn watch_profile(update: impl Fn(Option<Config>) + 'static) -> ProfileWatch {
    watch_snapshot(move |s| {
        update(
            s.filter(|v| v.valid)
                .and_then(|v| Config::parse(&v.text).ok()),
        )
    })
}
pub fn watch_snapshot(update: impl Fn(Option<Snapshot>) + 'static) -> ProfileWatch {
    let update: Update = Rc::new(update);
    let state = Rc::new(RefCell::new(State {
        signal: None,
        read: None,
    }));
    let s = state.clone();
    let cb = update.clone();
    let lost = state.clone();
    let watcher = Rc::new(RefCell::new(None));
    let acquired = watcher.clone();
    let task = gtk::glib::spawn_future_local(async move {
        let Ok(connection) = gio::bus_get_future(gio::BusType::Session).await else {
            update(None);
            return;
        };
        let id = gio::bus_watch_name_on_connection(
            &connection,
            IFACE,
            gio::BusNameWatcherFlags::AUTO_START,
            move |bus, _, owner| {
                s.borrow_mut().invalidate();
                let subscription = s.clone();
                let changed = cb.clone();
                let sub = bus.signal_subscribe(
                    Some(owner),
                    Some(IFACE),
                    Some("Changed"),
                    Some(PATH),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |conn, sender, _, _, _, _| read(conn, sender, &subscription, &changed),
                );
                s.borrow_mut().signal = Some((bus.clone(), sub));
                read(&bus, owner, &s, &cb)
            },
            move |_, _| {
                lost.borrow_mut().invalidate();
                update(None)
            },
        );
        acquired.replace(Some(id));
    });
    ProfileWatch {
        stop: Some(Box::new(move || {
            task.abort();
            if let Some(id) = watcher.take() {
                gio::bus_unwatch_name(id)
            }
            state.borrow_mut().invalidate()
        })),
    }
}
/// A visible label also names the field in the GTK accessibility tree.
pub fn label_for(text: &str, widget: &gtk::Widget) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.);
    l.set_mnemonic_widget(Some(widget));
    widget.update_relation(&[gtk::accessible::Relation::LabelledBy(&[l.upcast_ref()])]);
    l
}

/// One display-scoped GTK stylesheet per client process. GTK's own focus,
/// semantic colours, font size and accessibility theme take precedence.
pub struct Chrome {
    css: gtk::CssProvider,
    display: gtk::gdk::Display,
    settings: gtk::Settings,
    handler: RefCell<Option<gtk::glib::SignalHandlerId>>,
    shell: RefCell<aurora_core::config::ShellConfig>,
    refreshing: std::cell::Cell<bool>,
}
impl Chrome {
    pub fn install() -> Option<Rc<Self>> {
        let chrome = Rc::new(Self {
            css: gtk::CssProvider::new(),
            display: gtk::gdk::Display::default()?,
            settings: gtk::Settings::default()?,
            handler: RefCell::default(),
            shell: RefCell::default(),
            refreshing: Default::default(),
        });
        gtk::style_context_add_provider_for_display(
            &chrome.display,
            &chrome.css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        // The callback holds only the data it needs via a weak owner.
        let weak = Rc::downgrade(&chrome);
        let id = chrome.settings.connect_gtk_theme_name_notify(move |_| {
            if let Some(c) = weak.upgrade() {
                c.refresh()
            }
        });
        chrome.refresh();
        chrome.handler.replace(Some(id));
        Some(chrome)
    }
    pub fn configure(&self, shell: &aurora_core::config::ShellConfig) {
        if *self.shell.borrow() != *shell {
            let old = self.shell.replace(shell.clone());
            if old.gtk_theme != shell.gtk_theme {
                // Remove our previous override before checking the system theme.
                self.settings.reset_property("gtk-theme-name");
                let contrast = self
                    .settings
                    .gtk_theme_name()
                    .is_some_and(|n| n.to_ascii_lowercase().contains("highcontrast"));
                if !contrast && !shell.gtk_theme.is_empty() {
                    self.settings
                        .set_property("gtk-theme-name", &shell.gtk_theme);
                }
            }
            if old.icon_theme != shell.icon_theme {
                if shell.icon_theme.is_empty() {
                    self.settings.reset_property("gtk-icon-theme-name");
                } else {
                    self.settings
                        .set_property("gtk-icon-theme-name", &shell.icon_theme);
                }
            }
            self.refresh()
        }
    }
    fn refresh(&self) {
        use aurora_core::config::Theme;
        if self.refreshing.replace(true) {
            return;
        }
        let p = self.shell.borrow().clone();
        let contrast = self
            .settings
            .gtk_theme_name()
            .is_some_and(|s| s.to_ascii_lowercase().contains("highcontrast"));
        if contrast || p.theme == Theme::System {
            self.settings
                .reset_property("gtk-application-prefer-dark-theme")
        } else {
            self.settings
                .set_gtk_application_prefer_dark_theme(p.theme == Theme::Dark)
        }
        let mut css = String::new();
        if !contrast {
            if p.theme != Theme::System {
                let [bg, fg, ..] = p.chrome_palette();
                css.push_str(&format!(
                    ".aurora-chrome {{ background-color: #{bg:06x}; color: #{fg:06x}; }}"
                ));
            }
            if !p.font_family.is_empty()
                && p.font_family
                    .chars()
                    .all(|c| c.is_alphanumeric() || " -_".contains(c))
            {
                css.push_str(&format!(
                    ".aurora-chrome {{ font-family: \"{}\"; }}",
                    p.font_family
                ));
            }
            css.push_str(&format!(
                ".aurora-chrome .accent-mark {{ border-left: 3px solid #{:06x}; }}",
                p.accent
            ));
            // Square control edges and crisp focus outlines carry the pixel-world
            // visual language without replacing GTK's semantic/accessibility colours.
            css.push_str(&format!(
                ".aurora-chrome button, .aurora-chrome entry, .aurora-chrome spinbutton, .aurora-chrome dropdown, .aurora-chrome popover, .aurora-chrome menu, .aurora-chrome checkbutton, .aurora-chrome switch {{ border-radius: 0; box-shadow: none; }} .aurora-chrome button:hover {{ background-color: #{:06x}; }} .aurora-chrome button:focus, .aurora-chrome entry:focus {{ outline: 2px solid #{:06x}; outline-offset: 1px; }}",
                p.accent,
                p.accent
            ));
        }
        self.css.load_from_data(&css);
        self.refreshing.set(false);
    }
}
impl Drop for Chrome {
    fn drop(&mut self) {
        if let Some(id) = self.handler.take() {
            self.settings.disconnect(id)
        }
        gtk::style_context_remove_provider_for_display(&self.display, &self.css);
    }
}

/// One appearance subscription per process, shared by every application window.
pub fn application(id: &str, flags: gio::ApplicationFlags) -> gtk::Application {
    let app = gtk::Application::builder()
        .application_id(id)
        .flags(flags)
        .build();
    app.connect_startup(|app| {
        let chrome = Chrome::install();
        let watch = watch_profile(move |profile| {
            if let (Some(c), Some(p)) = (&chrome, profile) {
                c.configure(&p.shell)
            }
        });
        let watch = RefCell::new(Some(watch));
        app.connect_shutdown(move |_| {
            watch.take();
        });
    });
    app
}
pub fn app_window(
    app: &gtk::Application,
    title: &str,
) -> (gtk::ApplicationWindow, gtk::Box, gtk::HeaderBar) {
    let w = gtk::ApplicationWindow::builder()
        .application(app)
        .title(title)
        .default_width(900)
        .default_height(600)
        .build();
    let header = gtk::HeaderBar::new();
    w.set_titlebar(Some(&header));
    w.add_css_class("aurora-chrome");
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    w.set_child(Some(&body));
    (w, body, header)
}
pub fn action(
    window: &gtk::ApplicationWindow,
    name: &str,
    keys: &[&str],
    run: impl Fn() + 'static,
) {
    let a = gio::SimpleAction::new(name, None);
    a.connect_activate(move |_, _| run());
    window.add_action(&a);
    if let Some(app) = window.application() {
        app.set_accels_for_action(&format!("win.{name}"), keys);
    }
}

/// Confirm a potentially destructive action. Labels are plain text; cancellation
/// is the default even when a user presses Return as the dialog appears.
pub async fn confirm(
    parent: &gtk::ApplicationWindow,
    title: &str,
    detail: &str,
    verb: &str,
) -> bool {
    let dialog = gtk::MessageDialog::builder()
        .transient_for(parent)
        .destroy_with_parent(true)
        .modal(true)
        .text(title)
        .secondary_text(detail)
        .build();
    dialog.add_buttons(&[
        ("Cancel", gtk::ResponseType::Cancel),
        (verb, gtk::ResponseType::Ok),
    ]);
    dialog.set_default_response(gtk::ResponseType::Cancel);
    let accepted = dialog.run_future().await == gtk::ResponseType::Ok;
    dialog.destroy();
    accepted
}

pub mod desktop_dir;

/// Context menu for an owned GTK widget. Actions resolve through its existing
/// action groups. Leave secondary clicks on other Wayland surfaces untouched.
pub fn context_menu(widget: &impl IsA<gtk::Widget>, menu: &gio::Menu) {
    use gtk::{gdk, glib};
    fn show(w: &gtk::Widget, m: &gio::Menu, x: i32, y: i32) {
        let pop = gtk::PopoverMenu::from_model(Some(m));
        pop.set_parent(w);
        pop.set_pointing_to(Some(&gdk::Rectangle::new(x, y, 1, 1)));
        pop.connect_closed(|p| p.unparent());
        pop.popup();
    }
    let click = gtk::GestureClick::new();
    click.set_button(3);
    let m = menu.clone();
    click.connect_pressed(move |g, _, x, y| {
        if let Some(w) = g.widget() {
            show(&w, &m, x as i32, y as i32);
            g.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    widget.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    let m = menu.clone();
    keys.connect_key_pressed(move |k, key, _, mods| {
        if key == gdk::Key::Menu
            || (key == gdk::Key::F10 && mods.contains(gdk::ModifierType::SHIFT_MASK))
        {
            if let Some(w) = k.widget() {
                show(&w, &m, w.width() / 2, w.height() / 2);
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    widget.add_controller(keys);
}

/// Actions belong to the widget which was clicked, not the previously selected
/// row. The caller can bind stable item identity and revalidate it on invocation.
pub fn item_menu(
    widget: &impl IsA<gtk::Widget>,
    entries: &[(&'static str, &str)],
    invoke: impl Fn(&str) + 'static,
) {
    let group = gio::SimpleActionGroup::new();
    let model = gio::Menu::new();
    let invoke = Rc::new(invoke);
    for &(name, label) in entries {
        let a = gio::SimpleAction::new(name, None);
        let run = invoke.clone();
        a.connect_activate(move |_, _| run(name));
        group.add_action(&a);
        model.append(Some(label), Some(&format!("item.{name}")));
    }
    widget.insert_action_group("item", Some(&group));
    context_menu(widget, &model);
}

pub mod file_clipboard;
pub mod transfer;

pub mod icon_order;
