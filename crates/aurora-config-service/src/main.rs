//! Unprivileged Settings1 service. No GTK, display capability, device methods or shell commands.
mod store;
use std::{env, path::PathBuf, sync::Arc};
use store::{Edit, Store, LIMIT};
use zbus::{interface, object_server::SignalContext, DBusError};
const NAME: &str = "org.aurora.Settings1";
#[derive(Debug, DBusError)]
#[zbus(prefix = "org")]
enum Failure {
    #[zbus(name = "aurora.Settings1.Rejected")]
    Rejected(String),
    #[zbus(name = "aurora.Settings1.Unavailable")]
    Unavailable(String),
    #[zbus(name = "freedesktop.DBus.Error.LimitsExceeded")]
    Limit(String),
}
impl From<store::Error> for Failure {
    fn from(e: store::Error) -> Self {
        match e {
            store::Error::Rejected(s) => Self::Rejected(s.into()),
            store::Error::Unavailable => {
                Self::Unavailable("Could not safely read, validate or save configuration".into())
            }
        }
    }
}
struct Service {
    store: Arc<Store>,
    slots: async_lock::Semaphore,
    writer: async_lock::Mutex<()>,
}
impl Service {
    fn admit(&self, size: usize) -> Result<async_lock::SemaphoreGuard<'_>, Failure> {
        if size <= LIMIT + 128 {
            if let Some(guard) = self.slots.try_acquire() {
                return Ok(guard);
            }
        }
        Err(Failure::Limit("Queue or payload limit".into()))
    }
    async fn commit(
        &self,
        ctx: SignalContext<'_>,
        rev: &str,
        proposal: Option<&str>,
        restore: bool,
    ) -> Result<String, Failure> {
        let _slot = self.admit(rev.len() + proposal.map_or(0, str::len))?;
        let _writer = self.writer.lock().await;
        let s = self.store.clone();
        let rev = rev.to_owned();
        let proposal = proposal.map(str::to_owned);
        let result = blocking::unblock(move || {
            s.edit(
                &rev,
                match proposal.as_deref() {
                    Some(p) => Edit::Apply(p),
                    None if restore => Edit::Restore,
                    None => Edit::Reset,
                },
            )
        })
        .await?;
        Self::changed(&ctx, &result)
            .await
            .map_err(|_| Failure::Unavailable("Session bus unavailable".into()))?;
        Ok(result)
    }
}
#[interface(name = "org.aurora.Settings1")]
impl Service {
    #[zbus(out_args("revision", "text", "valid"))]
    async fn read(&self) -> Result<(String, String, bool), Failure> {
        let _slot = self.admit(0)?;
        let s = self.store.clone();
        Ok(blocking::unblock(move || s.read()).await?)
    }
    async fn apply(
        &self,
        revision: &str,
        text: &str,
        #[zbus(signal_context)] ctx: SignalContext<'_>,
    ) -> Result<String, Failure> {
        self.commit(ctx, revision, Some(text), false).await
    }
    async fn reset(
        &self,
        revision: &str,
        #[zbus(signal_context)] ctx: SignalContext<'_>,
    ) -> Result<String, Failure> {
        self.commit(ctx, revision, None, false).await
    }
    async fn restore_backup(
        &self,
        revision: &str,
        #[zbus(signal_context)] ctx: SignalContext<'_>,
    ) -> Result<String, Failure> {
        self.commit(ctx, revision, None, true).await
    }
    #[zbus(signal)]
    async fn changed(ctx: &SignalContext<'_>, revision: &str) -> zbus::Result<()>;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .filter(|p| p.is_absolute())
        .ok_or("Absolute config directory required")?;
    let conn = zbus::blocking::connection::Builder::session()?
        .serve_at(
            "/org/aurora/Settings1",
            Service {
                store: Arc::new(Store(root.join("aurora"))),
                slots: async_lock::Semaphore::new(8),
                writer: async_lock::Mutex::new(()),
            },
        )?
        .build()?;
    // No replacement/queue. Keep the process alive only as long as this session bus.
    let watch = zbus::blocking::MessageIterator::for_match_rule(
        zbus::MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameLost")?
            .add_arg(NAME)?
            .build(),
        &conn,
        Some(1),
    )?;
    let reply =
        conn.request_name_with_flags(NAME, zbus::fdo::RequestNameFlags::DoNotQueue.into())?;
    if reply != zbus::fdo::RequestNameReply::PrimaryOwner {
        return Err("Settings1 already running".into());
    }
    let _ = watch.into_iter().next();
    Ok(())
}
