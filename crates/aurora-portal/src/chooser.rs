//! Typed option validation happens before creating a dialog or exporting a request object.
use super::{Options, Reply};
use gtk::{gio, prelude::*};
use std::{ffi::OsString, os::unix::ffi::OsStringExt, path::PathBuf};
use zbus::zvariant::{OwnedValue, Value};
type Filter = (String, Vec<(u32, String)>);
type Choice = (String, String, Vec<(String, String)>, String);
type Dialog = (
    gtk::FileChooserDialog,
    Vec<(gtk::FileFilter, Filter)>,
    Vec<Choice>,
    Option<gtk::CheckButton>,
);
fn valid_choices(choices: &[Choice]) -> bool {
    let valid = |s: &str| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control);
    let mut ids = std::collections::HashSet::new();
    choices.len() <= 16
        && choices.iter().all(|(id, title, options, initial)| {
            let mut values = std::collections::HashSet::new();
            valid(id)
                && valid(title)
                && ids.insert(id)
                && options.len() <= 32
                && options
                    .iter()
                    .all(|(v, text)| valid(v) && valid(text) && values.insert(v))
                && (initial.is_empty()
                    || if options.is_empty() {
                        matches!(initial.as_str(), "true" | "false")
                    } else {
                        values.contains(initial)
                    })
        })
}
fn take<T: TryFrom<OwnedValue>>(map: &mut Options, k: &str) -> Option<Option<T>> {
    map.remove(k).map(T::try_from).transpose().ok()
}
fn path(value: Option<Vec<u8>>) -> Option<Option<PathBuf>> {
    let Some(mut bytes) = value else {
        return Some(None);
    };
    if bytes.last() == Some(&0) {
        bytes.pop();
    }
    if bytes.is_empty() {
        return Some(None);
    }
    if bytes.contains(&0) {
        return None;
    }
    let p = PathBuf::from(OsString::from_vec(bytes));
    p.is_absolute().then_some(Some(p))
}
fn label(s: &str, n: usize) -> String {
    s.chars().take(n).filter(|c| !c.is_control()).collect()
}
pub(crate) struct Spec {
    app: String,
    title: String,
    parent: String,
    save: bool,
    modal: bool,
    multiple: bool,
    directory: bool,
    folder: Option<PathBuf>,
    file: Option<PathBuf>,
    name: Option<String>,
    accept: Option<String>,
    choices: Vec<Choice>,
    filters: Vec<Filter>,
    current: Option<Filter>,
}
impl Spec {
    pub fn parse(
        app: &str,
        title: &str,
        parent: &str,
        save: bool,
        mut opts: Options,
    ) -> Option<Self> {
        let modal = take(&mut opts, "modal")?.unwrap_or(true);
        let multiple = !save && take(&mut opts, "multiple")?.unwrap_or(false);
        let directory = !save && take(&mut opts, "directory")?.unwrap_or(false);
        let folder = path(take(&mut opts, "current_folder")?)?;
        let file = if save {
            path(take(&mut opts, "current_file")?)?
        } else {
            None
        };
        let name: Option<String> = if save {
            take(&mut opts, "current_name")?
        } else {
            None
        };
        if name
            .as_ref()
            .is_some_and(|s| s.contains('/') || matches!(s.as_str(), "." | ".."))
        {
            return None;
        }
        let filters: Vec<Filter> = take(&mut opts, "filters")?.unwrap_or_default();
        let current: Option<Filter> = take(&mut opts, "current_filter")?;
        let accept = take(&mut opts, "accept_label")?;
        let choices: Vec<Choice> = take(&mut opts, "choices")?.unwrap_or_default();
        if !opts.is_empty()
            || !valid_choices(&choices)
            || filters.len() > 128
            || filters
                .iter()
                .chain(current.iter())
                .any(|(n, r)| n.is_empty() || r.len() > 128 || r.iter().any(|(k, _)| *k > 1))
        {
            return None;
        }
        if !parent.is_empty() && parent.strip_prefix("wayland:").unwrap_or("").is_empty() {
            return None;
        }
        Some(Self {
            app: label(app, 180),
            title: label(title, 180),
            parent: parent.into(),
            save,
            modal,
            multiple,
            directory,
            folder,
            file,
            name,
            accept,
            filters,
            choices,
            current,
        })
    }
    fn dialog(self) -> Option<Dialog> {
        let (action, verb) = if self.save {
            (gtk::FileChooserAction::Save, "Save file")
        } else if self.directory {
            (gtk::FileChooserAction::SelectFolder, "Select folder")
        } else {
            (gtk::FileChooserAction::Open, "Open file")
        };
        let accept = self
            .accept
            .as_deref()
            .map(|s| label(s, 80))
            .filter(|s| !s.is_empty());
        let dialog = gtk::FileChooserDialog::new(
            Some(format!("Aurora — {verb}")),
            None::<&gtk::Window>,
            action,
            &[
                ("_Cancel", gtk::ResponseType::Cancel),
                (accept.as_deref().unwrap_or(verb), gtk::ResponseType::Accept),
            ],
        );
        dialog.add_css_class("aurora-chrome");
        dialog.set_default_response(gtk::ResponseType::Accept);
        dialog.set_modal(self.modal);
        dialog.set_select_multiple(self.multiple);
        // FileChooser frontends may export writable documents when the backend
        // omits `writable`. Keep this consent separate from app-supplied choices.
        let edit = (!self.save && !self.app.is_empty()).then(|| {
            let b = gtk::CheckButton::with_label("Allow this application to edit the selection");
            dialog.content_area().prepend(&b);
            b
        });
        let app = if self.app.is_empty() {
            "Local application"
        } else {
            &self.app
        };
        let banner = gtk::Label::new(Some(&format!(
            "{verb} · {app}\n{}\n{}",
            self.title,
            label(self.accept.as_deref().unwrap_or(""), 80)
        )));
        banner.set_wrap(true);
        dialog.content_area().prepend(&banner);
        if let Some(p) = self.folder {
            dialog
                .set_current_folder(Some(&gio::File::for_path(p)))
                .ok()?;
        }
        if let Some(p) = self.file {
            dialog.set_file(&gio::File::for_path(p)).ok()?
        } else if let Some(n) = self.name {
            dialog.set_current_name(&n)
        }
        // current_filter selects a supplied filter; it does not grant an
        // additional rule when the caller did not list it.
        let filters = self
            .filters
            .into_iter()
            .map(|spec| {
                let f = gtk::FileFilter::new();
                f.set_name(Some(&label(&spec.0, 100)));
                for (k, p) in &spec.1 {
                    if *k == 0 {
                        f.add_pattern(p)
                    } else {
                        f.add_mime_type(p)
                    }
                }
                dialog.add_filter(&f);
                if self.current.as_ref() == Some(&spec) {
                    dialog.set_filter(&f)
                }
                (f, spec)
            })
            .collect();
        if !self.parent.is_empty() {
            gtk::prelude::WidgetExt::realize(&dialog);
            let top = dialog
                .surface()?
                .downcast::<gdk4_wayland::WaylandToplevel>()
                .ok()?;
            if !top.set_transient_for_exported(self.parent.strip_prefix("wayland:")?) {
                return None;
            }
        }
        for (id, title, options, initial) in &self.choices {
            let options = options
                .iter()
                .map(|(v, n)| (v.as_str(), n.as_str()))
                .collect::<Vec<_>>();
            dialog.add_choice(id.as_str(), title.as_str(), &options);
            if !initial.is_empty() {
                dialog.set_choice(id, initial);
            }
        }
        Some((dialog, filters, self.choices, edit))
    }
    pub async fn show(
        self,
        cancel: async_channel::Receiver<()>,
        timeout: std::time::Duration,
    ) -> Reply {
        // Close/owner loss can arrive after admission but before this GTK task
        // first runs. A cancelled request must never flash a fresh chooser.
        if !matches!(cancel.try_recv(), Err(async_channel::TryRecvError::Empty)) {
            return (1, Options::new());
        }
        let save = self.save;
        let Some((dialog, filters, choices, edit)) = self.dialog() else {
            return super::reject();
        };
        // The cancel gesture belongs to this dialog, not to the focused file
        // list or an editable path. Use the same response as the Cancel button;
        // the owning request remains solely responsible for sending its reply.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let chooser = dialog.downgrade();
        keys.connect_key_pressed(move |_, key, _, mods| {
            if key == gtk::gdk::Key::Escape && mods.is_empty() {
                if let Some(d) = chooser.upgrade() {
                    d.response(gtk::ResponseType::Cancel);
                }
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
        dialog.add_controller(keys);
        let outcome = gtk::glib::future_with_timeout(
            timeout,
            futures_lite::future::or(
                async {
                    let _ = cancel.recv().await;
                    gtk::ResponseType::Cancel
                },
                dialog.run_future(),
            ),
        )
        .await;
        let mut result = (1, Options::new());
        if outcome == Ok(gtk::ResponseType::Accept) {
            let files = dialog.files();
            let selected = (|| {
                let n = files.n_items();
                if !(1..=256).contains(&n) {
                    return None;
                }
                let mut uris = vec![];
                for i in 0..n {
                    let f = files.item(i)?.downcast::<gio::File>().ok()?;
                    if !f.is_native() {
                        return None;
                    }
                    uris.push(f.uri().to_string())
                }
                let mut opts = Options::new();
                opts.insert(
                    "writable".into(),
                    (save || edit.as_ref().is_some_and(|b| b.is_active())).into(),
                );
                opts.insert("uris".into(), Value::from(uris).try_to_owned().ok()?);
                if let Some(f) = dialog.filter() {
                    if let Some((_, spec)) = filters.into_iter().find(|(v, _)| *v == f) {
                        opts.insert(
                            "current_filter".into(),
                            Value::from(spec).try_to_owned().ok()?,
                        );
                    }
                }
                if !choices.is_empty() {
                    let mut values = Vec::new();
                    for (id, _, allowed, _) in choices {
                        let value = dialog.choice(&id)?.to_string();
                        if !(if allowed.is_empty() {
                            matches!(value.as_str(), "true" | "false")
                        } else {
                            allowed.iter().any(|(v, _)| v == &value)
                        }) {
                            return None;
                        }
                        values.push((id, value));
                    }
                    opts.insert("choices".into(), Value::from(values).try_to_owned().ok()?);
                }
                Some(opts)
            })();
            result = selected.map(|v| (0, v)).unwrap_or_else(super::reject)
        }
        dialog.destroy();
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choices_require_unique_ids_and_declared_initial_values() {
        fn flag(id: &str, value: &str) -> Choice {
            (id.into(), "Include extras".into(), vec![], value.into())
        }
        let menu = (
            "mode".into(),
            "Encoding".into(),
            vec![("utf8".into(), "Unicode".into())],
            "utf8".into(),
        );
        assert!(valid_choices(&[flag("extra", "false"), menu.clone()]));
        assert!(!valid_choices(&[
            flag("extra", "true"),
            flag("extra", "false")
        ]));
        assert!(!valid_choices(&[flag("extra", "on")]));
        let mut missing = menu.clone();
        missing.3 = "other".into();
        assert!(!valid_choices(&[missing]));
        let mut duplicate = menu;
        duplicate.2.push(duplicate.2[0].clone());
        assert!(!valid_choices(&[duplicate]));
        assert!(!valid_choices(
            &(0..17)
                .map(|n| flag(&n.to_string(), "true"))
                .collect::<Vec<_>>()
        ));
    }
    #[test]
    fn cancellation_before_dispatch_needs_no_display() {
        let spec = Spec::parse("", "", "", false, Options::new()).unwrap();
        let (tx, rx) = async_channel::bounded(1);
        tx.try_send(()).unwrap();
        let (code, fields) =
            futures_lite::future::block_on(spec.show(rx, std::time::Duration::ZERO));
        assert_eq!(code, 1);
        assert!(fields.is_empty());
    }
    #[test]
    fn missing_request_owner_never_maps() {
        let spec = Spec::parse("", "", "", false, Options::new()).unwrap();
        let (tx, rx) = async_channel::bounded(1);
        drop(tx);
        let (code, fields) =
            futures_lite::future::block_on(spec.show(rx, std::time::Duration::ZERO));
        assert_eq!(code, 1);
        assert!(fields.is_empty());
    }
    #[test]
    fn unsupported_options_and_parents_fail_closed() {
        let mut o = Options::new();
        o.insert("whatever".into(), true.into());
        assert!(Spec::parse("", "", "", false, o).is_none());
        assert!(Spec::parse("", "", "x11:42", true, Options::new()).is_none());
        assert!(Spec::parse("", "", "", false, Options::new()).is_some());
    }
}
