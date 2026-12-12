//! Destructive fixture operations require the isolated test-audio.sh endpoint.
use aurora_system_services::audio::{self, Action, Kind};
use gio::glib;
use std::{cell::Cell, rc::Rc, time::Duration};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::var("PIPEWIRE_RUNTIME_DIR")?;
    if std::env::var("PULSE_SERVER")? != format!("unix:{root}/pulse/native")
        || std::env::var("AURORA_PRIVATE_AUDIO_FIXTURE").as_deref() != Ok("1")
    {
        return Err("Private test fixture required".into());
    }
    glib::MainContext::default().block_on(async {
        let (tx, rx) = async_channel::bounded(1);
        let used = Rc::new(Cell::new(false));
        let _m = audio::monitor(false, move |r, t| {
            let Ok(rows) = r else { return };
            if used.get() {
                return;
            }
            let Some(row) = rows
                .iter()
                .find(|r| {
                    r.kind == Kind::Sink
                        && r.default
                        && r.percent == Some(31)
                        && r.mute == Some(false)
                        && r.actionable()
                })
                .cloned()
            else {
                return;
            };
            if !rows.iter().any(|r| r.kind == Kind::Source) {
                return;
            }
            used.set(true);
            let tx = tx.clone();
            glib::spawn_future_local(async move {
                let res = t.invoke(&row, Action::Mute(true)).await;
                let _ = tx.try_send(res);
            });
        });
        glib::future_with_timeout(Duration::from_secs(12), rx.recv()).await???;
        if !audio::snapshot(false)
            .await?
            .iter()
            .any(|r| r.kind == Kind::Sink && r.default && r.mute == Some(true))
        {
            return Err("default sink was not muted".into());
        }
        Ok(())
    })
}
