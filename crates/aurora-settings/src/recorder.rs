//! Transient, focused recorder. Never retain an event stream, text, or keycode.
use gtk::{gdk, glib, prelude::*};
pub fn open(field: &gtk::Entry) {
    let Some(parent) = field.root().and_downcast::<gtk::Window>() else {
        return;
    };
    let dialog = gtk::Window::builder()
        .modal(true)
        .transient_for(&parent)
        .title("Record function shortcut")
        .default_width(340)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let note = gtk::Label::new(Some(
        "Press a function, navigation or multimedia key with the desired modifiers.",
    ));
    note.set_wrap(true);
    body.append(&note);
    let accept = gtk::Button::with_label("Use shortcut");
    accept.set_sensitive(false);
    body.append(&accept);
    let cancel = gtk::Button::with_label("Cancel");
    body.append(&cancel);
    dialog.set_child(Some(&body));
    let chord = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
    let captured = chord.clone();
    let key = gtk::EventControllerKey::new();
    key.set_propagation_phase(gtk::PropagationPhase::Capture);
    let use_key = accept.clone();
    key.connect_key_pressed(move |_, k, _, mods| {
        let Some(name) = k.name() else {
            return glib::Propagation::Proceed;
        };
        let lower = name.to_ascii_lowercase();
        let supported = lower
            .strip_prefix('f')
            .and_then(|n| n.parse::<u32>().ok())
            .and_then(aurora_core::function_row::function)
            .is_some()
            || matches!(
                lower.as_str(),
                "home"
                    | "end"
                    | "insert"
                    | "delete"
                    | "page_up"
                    | "page_down"
                    | "prior"
                    | "next"
                    | "left"
                    | "right"
                    | "up"
                    | "down"
            )
            || aurora_core::function_row::SPECIAL
                .iter()
                .any(|s| s.name.eq_ignore_ascii_case(&name));
        if !supported {
            return glib::Propagation::Proceed;
        }
        let mut bits = Vec::new();
        for (m, text) in [
            (gdk::ModifierType::CONTROL_MASK, "ctrl"),
            (gdk::ModifierType::SHIFT_MASK, "shift"),
            (gdk::ModifierType::ALT_MASK, "alt"),
            (gdk::ModifierType::SUPER_MASK, "super"),
        ] {
            if mods.contains(m) {
                bits.push(text);
            }
        }
        bits.push(&lower);
        let result = bits.join("+");
        note.set_text(&format!("Detected: {result}. Not executed."));
        captured.replace(Some(result));
        use_key.set_sensitive(true);
        glib::Propagation::Stop
    });
    dialog.add_controller(key);
    dialog.connect_map(|d| {
        if let Some(s) = d.surface().and_downcast::<gdk::Toplevel>() {
            s.inhibit_system_shortcuts(None::<&gdk::Event>);
        }
    });
    dialog.connect_unmap(|d| {
        if let Some(s) = d.surface().and_downcast::<gdk::Toplevel>() {
            s.restore_system_shortcuts();
        }
    });
    let weak = dialog.downgrade();
    let entry = field.clone();
    accept.connect_clicked(move |_| {
        if let Some(c) = chord.borrow().as_ref() {
            entry.set_text(c);
        }
        if let Some(w) = weak.upgrade() {
            w.close();
        }
    });
    let weak = dialog.downgrade();
    cancel.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            w.close();
        }
    });
    dialog.present();
}
