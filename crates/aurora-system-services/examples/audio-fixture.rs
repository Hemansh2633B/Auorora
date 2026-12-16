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
        assert_eq!(audio::hotkey("mute").await?, "31%");
        assert_eq!(audio::hotkey("volume_up").await?, "36%");
        assert_eq!(audio::hotkey("volume_down").await?, "31%");
        let mic = audio::snapshot(false)
            .await?
            .into_iter()
            .find(|r| r.kind == Kind::Source && r.default)
            .ok_or("no default fixture source")?;
        let before = mic.mute.ok_or("no fixture mute state")?;
        assert_eq!(audio::hotkey("mic_mute").await? == "Muted", !before);
        assert_eq!(audio::hotkey("mic_mute").await? == "Muted", before);
        Ok(())
    })
}
