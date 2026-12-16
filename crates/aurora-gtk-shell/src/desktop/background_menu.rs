//! Keep desktop actions in the background layer's GTK tree. A layer surface
//! isn't an XDG toplevel; a transient menu mustn't depend on a second window
//! receiving a popup configure/grab before its actions become usable.
use super::*;

pub(super) fn install(d: &Rc<Desktop>, entries: &[(&'static str, &str)]) {
    let host = &d.widget;
    host.set_focusable(true);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let menu = gtk::ScrolledWindow::builder()
        .child(&list)
        .halign(gtk::Align::Start)
        .valign(gtk::Align::Start)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .visible(false)
        .build();
    menu.add_css_class("card");
    menu.update_property(&[gtk::accessible::Property::Label("Desktop actions")]);
    host.add_overlay(&menu);
    for &(action, label) in entries {
        let button = gtk::Button::with_label(label);
        let weak = Rc::downgrade(d);
        let popup = menu.downgrade();
        button.connect_clicked(move |_| {
            if let Some(m) = popup.upgrade() {
                m.set_visible(false);
            }
            if let Some(d) = weak.upgrade() {
                d.widget.grab_focus();
                d.action(action);
            }
        });
        list.append(&button);
    }
    let show = {
        let weak = host.downgrade();
        let menu = menu.downgrade();
        move |x: i32, y: i32| {
            let (Some(host), Some(menu)) = (weak.upgrade(), menu.upgrade()) else {
                return;
            };
            menu.set_max_content_height(host.height().max(1));
            menu.set_visible(true);
            let (_, w, _, _) = list.measure(gtk::Orientation::Horizontal, -1);
            let (_, h, _, _) = list.measure(gtk::Orientation::Vertical, w);
            menu.set_margin_start(x.clamp(0, (host.width() - w - 16).max(0)));
            menu.set_margin_top(y.clamp(0, (host.height() - h - 16).max(0)));
            if let Some(first) = list.first_child() {
                first.grab_focus();
            }
        }
    };
    let click = gtk::GestureClick::new();
    click.set_button(0);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let popup = menu.clone();
    let open = show.clone();
    click.connect_pressed(move |g, _, x, y| {
        let Some(host) = g.widget() else {
            return;
        };
        let mut at = host.pick(x, y, gtk::PickFlags::DEFAULT);
        let mut item = false;
        while let Some(w) = at {
            if &w == popup.upcast_ref::<gtk::Widget>() {
                return;
            }
            item |= w.is::<gtk::FlowBoxChild>() || w.is::<gtk::Button>();
            at = w.parent();
        }
        popup.set_visible(false);
        if g.current_button() == 3 && !item {
            g.set_state(gtk::EventSequenceState::Claimed);
            open(x as i32, y as i32);
        }
    });
    host.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    let popup = menu.clone();
    let weak = host.downgrade();
    keys.connect_key_pressed(move |_, key, _, mods| {
        if let Some(host) = weak.upgrade() {
            if key == gdk::Key::Escape && popup.is_visible() {
                popup.set_visible(false);
                host.grab_focus();
                return glib::Propagation::Stop;
            }
            if key == gdk::Key::Menu
                || (key == gdk::Key::F10 && mods.contains(gdk::ModifierType::SHIFT_MASK))
            {
                show(host.width() / 2, host.height() / 2);
                return glib::Propagation::Stop;
            }
        }
        glib::Propagation::Proceed
    });
    host.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    let popup = menu.downgrade();
    focus.connect_leave(move |_| {
        if let Some(popup) = popup.upgrade() {
            popup.set_visible(false);
        }
    });
    menu.add_controller(focus);
    host.connect_unmap(move |_| menu.set_visible(false));
}
