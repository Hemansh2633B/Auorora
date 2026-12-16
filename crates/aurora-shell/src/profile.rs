//! Bridge the existing GIO subscription onto calloop without a polling timer.
//! Wayland objects never leave the shell thread. At most one layout waits for it.
use aurora_core::config::ShellConfig;
use gdk_pixbuf::glib;
use smithay_client_toolkit::reexports::calloop::LoopSignal;
use std::{
    sync::{Arc, Mutex},
    thread,
};

pub(super) struct Watch {
    pending: Arc<Mutex<Option<ShellConfig>>>,
    stop: async_channel::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Watch {
    pub fn start(signal: LoopSignal) -> Option<Self> {
        let pending = Arc::new(Mutex::new(None));
        let latest = pending.clone();
        let (stop, closed) = async_channel::bounded::<()>(1);
        let worker = thread::Builder::new()
            .name("aurora-profile".into())
            .spawn(move || {
                let ctx = glib::MainContext::new();
                let _ = ctx.with_thread_default(|| {
                    ctx.block_on(async {
                        let _watch = aurora_profile_client::watch_profile(move |c| {
                            if let Some(c) = c {
                                latest.lock().unwrap().replace(c.shell);
                                signal.wakeup();
                            } else {
                                // Do not consume a queued result from a departed owner.
                                latest.lock().unwrap().take();
                            }
                        });
                        let _ = closed.recv().await;
                    })
                });
            })
            .inspect_err(|e| eprintln!("panel profile subscription unavailable: {e}"))
            .ok()?;
        Some(Self {
            pending,
            stop,
            worker: Some(worker),
        })
    }
    pub fn take(&self) -> Option<ShellConfig> {
        self.pending.lock().unwrap().take()
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.close();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
