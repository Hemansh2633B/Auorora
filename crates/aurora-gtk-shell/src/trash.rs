//! One bounded read-only sampler for all panels displaying the Trash widget.
use gtk::{glib, prelude::*};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    time::Duration,
};

pub(super) struct Status {
    buttons: RefCell<Vec<glib::WeakRef<gtk::Button>>>,
    last: RefCell<String>,
    worker: RefCell<Option<glib::JoinHandle<()>>>,
}
impl Drop for Status {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.get_mut().take() {
            worker.abort();
        }
    }
}
impl Status {
    pub(super) fn attach(slot: &RefCell<Weak<Self>>, button: &gtk::Button) -> Rc<Self> {
        let existing = slot.borrow().upgrade();
        let state = existing.unwrap_or_else(|| {
            let state = Rc::new(Self {
                buttons: Default::default(),
                last: RefCell::new("Trash · Counting…".into()),
                worker: Default::default(),
            });
            let weak = Rc::downgrade(&state);
            slot.replace(weak.clone());
            state
                .worker
                .replace(Some(glib::spawn_future_local(async move {
                    loop {
                        let result = aurora_ui::trash::listing(false, |_, _| {}).await;
                        let seconds = if result.is_ok() { 10 } else { 60 };
                        let text = match result {
                            Ok((0, false)) => "Trash · Empty".into(),
                            Ok((n, true)) => format!("Trash · {n}+"),
                            Ok((n, false)) => format!("Trash · {n}"),
                            Err(_) => "Trash · Unavailable".into(),
                        };
                        if let Some(state) = weak.upgrade() {
                            state.buttons.borrow_mut().retain(|w| {
                                if let Some(b) = w.upgrade() {
                                    b.set_label(&text);
                                    true
                                } else {
                                    false
                                }
                            });
                            state.last.replace(text);
                        } else {
                            break;
                        }
                        glib::timeout_future(Duration::from_secs(seconds)).await;
                    }
                })));
            state
        });
        button.set_label(&state.last.borrow());
        state.buttons.borrow_mut().push(button.downgrade());
        state
    }
}
