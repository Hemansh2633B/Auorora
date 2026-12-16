//! A backend selects one installed ID from the frontend's offer. It never
//! opens the URI, launches a process, or changes a MIME association itself.
use super::*;
use gtk::prelude::*;
use std::collections::HashSet;
#[derive(Clone)]
pub(super) struct Offer {
    choices: Arc<Mutex<Vec<String>>>,
    update: Sender<()>,
}
impl Offer {
    fn valid(ids: &[String]) -> bool {
        ids.len() <= 128
            && ids.iter().all(|s| {
                !s.is_empty()
                    && s.len() < 256
                    && !s.contains('/')
                    && !s.chars().any(char::is_control)
            })
    }
    pub(super) fn contains(&self, id: &str) -> bool {
        self.choices.lock().is_ok_and(|v| v.iter().any(|s| s == id))
    }
    fn replace(&self, ids: Vec<String>) -> bool {
        if !Self::valid(&ids) {
            return false;
        }
        if let Ok(mut v) = self.choices.lock() {
            *v = ids;
            let _ = self.update.try_send(());
            true
        } else {
            false
        }
    }
}
pub(super) struct Apps {
    pub(super) offer: Offer,
    updates: Receiver<()>,
    caller: String,
    content_type: String,
    parent: String,
    last: String,
    modal: bool,
}
impl Apps {
    fn parse(
        caller: &str,
        parent: &str,
        choices: Vec<String>,
        mut options: Options,
    ) -> Option<Self> {
        if !Offer::valid(&choices)
            || (!parent.is_empty()
                && !parent
                    .strip_prefix("wayland:")
                    .is_some_and(|s| !s.is_empty() && s.len() <= 512))
        {
            return None;
        }
        let last = options
            .remove("last_choice")
            .map(String::try_from)
            .transpose()
            .ok()?
            .unwrap_or_default();
        let modal = options
            .remove("modal")
            .map(bool::try_from)
            .transpose()
            .ok()?
            .unwrap_or(true);
        let content_type = options
            .remove("content_type")
            .map(String::try_from)
            .transpose()
            .ok()?
            .unwrap_or_default();
        for k in ["uri", "filename", "activation_token"] {
            if let Some(v) = options.remove(k) {
                String::try_from(v).ok()?;
            }
        }
        if !options.is_empty() {
            return None;
        }
        let (update, updates) = async_channel::bounded(1);
        Some(Self {
            offer: Offer {
                choices: Arc::new(Mutex::new(choices)),
                update,
            },
            updates,
            caller: caller
                .chars()
                .filter(|c| !c.is_control())
                .take(180)
                .collect(),
            content_type: content_type
                .chars()
                .filter(|c| !c.is_control())
                .take(120)
                .collect(),
            parent: parent.into(),
            last,
            modal,
        })
    }
    pub(super) async fn show(self, cancel: Receiver<()>, timeout: Duration) -> Reply {
        if !matches!(cancel.try_recv(), Err(async_channel::TryRecvError::Empty)) {
            return (1, Options::new());
        }
        let dialog = gtk::Dialog::builder()
            .title("Aurora — Open with")
            .modal(self.modal)
            .build();
        dialog.add_button("Cancel", gtk::ResponseType::Cancel);
        dialog.add_button("Open", gtk::ResponseType::Accept);
        let caller = if self.caller.is_empty() {
            "Local application"
        } else {
            &self.caller
        };
        dialog.content_area().append(&gtk::Label::new(Some(&format!(
            "{caller} requests an application to open a resource"
        ))));
        if !self.content_type.is_empty() {
            dialog.content_area().append(&gtk::Label::new(Some(&format!(
                "Resource type: {}",
                self.content_type
            ))));
        }
        let list = gtk::ComboBoxText::new();
        let weak = dialog.downgrade();
        list.connect_changed(move |combo| {
            if let Some(d) = weak.upgrade() {
                d.set_response_sensitive(gtk::ResponseType::Accept, combo.active_id().is_some());
            }
        });
        dialog.content_area().append(&list);
        let fill = |initial: bool| {
            let active = list.active_id();
            list.remove_all();
            let mut seen = HashSet::new();
            if let Ok(choices) = self.offer.choices.lock() {
                for id in choices.iter() {
                    if !seen.insert(id) {
                        continue;
                    }
                    if let Some(a) =
                        aurora_shell_common::launch::registered(&format!("{id}.desktop"))
                    {
                        list.append(Some(id), &a.display_name());
                    }
                }
            }
            if !active.is_some_and(|id| list.set_active_id(Some(&id)))
                && initial
                && !list.set_active_id(Some(&self.last))
            {
                list.set_active(Some(0));
            }
            dialog.set_response_sensitive(gtk::ResponseType::Accept, list.active_id().is_some());
        };
        fill(true);
        if !self.parent.is_empty() {
            gtk::prelude::WidgetExt::realize(&dialog);
            if !dialog
                .surface()
                .and_then(|s| s.downcast::<gdk4_wayland::WaylandToplevel>().ok())
                .is_some_and(|s| s.set_transient_for_exported(&self.parent[8..]))
            {
                dialog.destroy();
                return reject();
            }
        }
        let update = async {
            while self.updates.recv().await.is_ok() {
                fill(false);
            }
            gtk::ResponseType::Cancel
        };
        let result = glib::future_with_timeout(
            timeout,
            futures_lite::future::or(
                dialog.run_future(),
                futures_lite::future::or(
                    async {
                        let _ = cancel.recv().await;
                        gtk::ResponseType::Cancel
                    },
                    update,
                ),
            ),
        )
        .await;
        let id = list.active_id();
        dialog.destroy();
        if result != Ok(gtk::ResponseType::Accept) {
            return (1, Options::new());
        }
        let Some(id) = id.filter(|s| {
            self.offer.contains(s)
                && aurora_shell_common::launch::registered(&format!("{s}.desktop")).is_some()
        }) else {
            return reject();
        };
        let mut values = Options::new();
        values.insert(
            "choice".into(),
            Value::from(id.as_str()).try_to_owned().unwrap(),
        );
        (0, values)
    }
}
pub(super) struct AppBackend(pub Backend);
#[interface(name = "org.freedesktop.impl.portal.AppChooser")]
impl AppBackend {
    #[allow(clippy::too_many_arguments)]
    #[zbus(out_args("response", "results"))]
    async fn choose_application(
        &self,
        handle: OwnedObjectPath,
        app_id: &str,
        parent_window: &str,
        choices: Vec<String>,
        options: Options,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] c: &Connection,
    ) -> zbus::fdo::Result<(u32, Options)> {
        let sender = access(&self.0.auth, &h)?.to_owned();
        if h.primary().body_len() > 65536 {
            return Ok(reject());
        }
        let Some(spec) = Apps::parse(app_id, parent_window, choices, options) else {
            return Ok(reject());
        };
        self.0.present(c, sender, handle, Job::Apps(spec)).await
    }
    async fn update_choices(
        &self,
        handle: OwnedObjectPath,
        choices: Vec<String>,
        #[zbus(header)] h: Header<'_>,
        #[zbus(connection)] c: &Connection,
    ) -> zbus::fdo::Result<()> {
        let sender = access(&self.0.auth, &h)?.to_owned();
        if !owns_frontend(c, &sender).await {
            return Err(zbus::fdo::Error::AccessDenied(
                "Portal frontend required".into(),
            ));
        }
        let auth = self
            .0
            .auth
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("Authority unavailable".into()))?;
        if h.primary().body_len() > 65536
            || auth.owner.as_ref() != Some(&sender)
            || !auth
                .offers
                .get(handle.as_str())
                .is_some_and(|o| o.replace(choices))
        {
            return Err(zbus::fdo::Error::InvalidArgs(
                "No matching active application offer".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updated_offers_revoke_removed_ids_and_coalesce_notifications() {
        let apps = Apps::parse("caller", "", vec!["org.example.A".into()], Options::new()).unwrap();
        assert!(apps.offer.contains("org.example.A"));
        assert!(apps.offer.replace(vec!["org.example.B".into()]));
        assert!(!apps.offer.contains("org.example.A"));
        assert!(!apps.offer.replace(vec!["../C".into()]));
        assert!(apps.offer.contains("org.example.B"));
        assert!(apps.offer.replace(vec![]));
        assert!(!apps.offer.contains("org.example.B"));
        assert!(apps.updates.try_recv().is_ok());
        assert!(apps.updates.try_recv().is_err());
    }
}
