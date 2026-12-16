//! Staged edits: only Page's revision-checked Settings1 Apply writes the document.
use aurora_core::panels::{
    Align, Edge, Kind, Panel, PanelId, PanelPreset, Style, Visibility, Widget,
};
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use toml_edit::DocumentMut;
pub struct Editor {
    host: gtk::Box,
    draft: RefCell<Vec<Panel>>,
    dirty: Cell<bool>,
}
impl Editor {
    pub fn new(host: &gtk::Box) -> Rc<Self> {
        Rc::new(Self {
            host: host.clone(),
            draft: Default::default(),
            dirty: Cell::new(false),
        })
    }
    pub fn load(self: &Rc<Self>, panels: Vec<Panel>) {
        self.draft.replace(panels);
        self.dirty.set(false);
        self.render();
    }
    pub fn apply(&self, doc: &mut DocumentMut) -> Result<(), String> {
        if self.dirty.get() {
            patch(doc, &self.draft.borrow())?;
        }
        Ok(())
    }
    fn button(
        self: &Rc<Self>,
        row: &gtk::Box,
        label: &str,
        enabled: bool,
        f: impl Fn(&mut Vec<Panel>) + 'static,
    ) {
        let b = gtk::Button::with_label(label);
        b.set_sensitive(enabled);
        row.append(&b);
        let weak = Rc::downgrade(self);
        b.connect_clicked(move |_| {
            if let Some(e) = weak.upgrade() {
                f(&mut e.draft.borrow_mut());
                e.dirty.set(true);
                e.render();
            }
        });
    }
    fn field(
        self: &Rc<Self>,
        row: &gtk::Box,
        i: usize,
        label: &str,
        widget: &impl IsA<gtk::Widget>,
    ) {
        let text = gtk::Label::new(Some(label));
        text.set_mnemonic_widget(Some(widget));
        row.append(&text);
        widget
            .as_ref()
            .update_property(&[gtk::accessible::Property::Label(&format!(
                "{} {label}",
                self.draft.borrow()[i].id.0
            ))]);
        row.append(widget);
    }
    fn choice<T: Copy + PartialEq + 'static>(
        self: &Rc<Self>,
        row: &gtk::Box,
        i: usize,
        label: &str,
        choices: &'static [(&str, T)],
        value: T,
        set: impl Fn(&mut Panel, T) + 'static,
    ) {
        let combo = gtk::ComboBoxText::new();
        for (name, _) in choices {
            combo.append_text(name)
        }
        combo.set_active(
            choices
                .iter()
                .position(|(_, v)| *v == value)
                .map(|x| x as u32),
        );
        self.field(row, i, label, &combo);
        let weak = Rc::downgrade(self);
        combo.connect_changed(move |c| {
            if let (Some(e), Some(n)) = (weak.upgrade(), c.active()) {
                set(&mut e.draft.borrow_mut()[i], choices[n as usize].1);
                e.dirty.set(true);
            }
        });
    }
    fn render(self: &Rc<Self>) {
        while let Some(w) = self.host.first_child() {
            self.host.remove(&w)
        }
        let draft = self.draft.borrow();
        self.host.append(&gtk::Label::new(Some(
            "Panel layout · Save to apply to the default profile in either shell. Reload discards edits.",
        )));
        for (label, preset) in [
            ("Add panel", PanelPreset::Standard),
            ("Add empty panel", PanelPreset::Empty),
            ("Add floating dock", PanelPreset::Dock),
        ] {
            self.button(&self.host, label, draft.len() < 8, move |v| {
                let n = (1..)
                    .find(|n| !v.iter().any(|p| p.id.0 == format!("panel-{n}")))
                    .unwrap();
                v.push(preset.instantiate(PanelId(format!("panel-{n}"))));
            });
        }
        self.button(
            &self.host,
            "Restore default panels",
            !draft.iter().any(|p| p.locked),
            |v| *v = vec![Panel::default()],
        );
        for (i, p) in draft.iter().enumerate() {
            let frame = gtk::Frame::new(Some(&p.id.0));
            let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
            self.host.append(&frame);
            frame.set_child(Some(&content));
            self.button(
                &content,
                if p.locked {
                    "Unlock panel"
                } else {
                    "Lock panel"
                },
                true,
                move |v| v[i].locked = !v[i].locked,
            );
            if p.locked {
                continue;
            }
            self.button(&content, "Remove panel", true, move |v| {
                v.remove(i);
            });
            let out = gtk::Entry::new();
            out.set_text(&p.output);
            out.set_max_length(48);
            self.field(&content, i, "Output (* for all)", &out);
            let weak = Rc::downgrade(self);
            out.connect_changed(move |t| {
                if let Some(e) = weak.upgrade() {
                    e.draft.borrow_mut()[i].output = t.text().into();
                    e.dirty.set(true)
                }
            });
            self.choice(
                &content,
                i,
                "Edge",
                &[
                    ("Top", Edge::Top),
                    ("Bottom", Edge::Bottom),
                    ("Left", Edge::Left),
                    ("Right", Edge::Right),
                ],
                p.edge,
                |p, v| p.edge = v,
            );
            self.choice(
                &content,
                i,
                "Alignment",
                &[
                    ("Center", Align::Center),
                    ("Start", Align::Start),
                    ("End", Align::End),
                ],
                p.align,
                |p, v| p.align = v,
            );
            self.choice(
                &content,
                i,
                "Visibility",
                &[
                    ("Reserve work area", Visibility::Reserve),
                    ("Overlay", Visibility::Overlay),
                ],
                p.visibility,
                |p, v| p.visibility = v,
            );
            self.choice(
                &content,
                i,
                "Style",
                &[("Chrome", Style::Chrome), ("Accent", Style::Accent)],
                p.style,
                |p, v| p.style = v,
            );
            for (label, value, low, high, set) in [
                (
                    "Thickness",
                    p.thickness,
                    24.,
                    128.,
                    (|p: &mut Panel, n| p.thickness = n) as fn(&mut Panel, u16),
                ),
                ("Length (0 = fill)", p.length, 0., 4096., |p, n| {
                    p.length = n
                }),
                ("Edge gap", p.inset, 0., 64., |p, n| p.inset = n),
            ] {
                let spin = gtk::SpinButton::with_range(low, high, 1.);
                spin.set_value(f64::from(value));
                self.field(&content, i, label, &spin);
                let weak = Rc::downgrade(self);
                spin.connect_value_changed(move |s| {
                    if let Some(e) = weak.upgrade() {
                        let mut d = e.draft.borrow_mut();
                        set(&mut d[i], s.value_as_int() as u16);
                        e.dirty.set(true)
                    }
                });
            }
            for (j, w) in p.widgets.iter().enumerate() {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                content.append(&row);
                row.append(&gtk::Label::new(Some(w.kind.label())));
                self.button(&row, "Earlier", j > 0, move |v| v[i].widgets.swap(j, j - 1));
                self.button(&row, "Later", j + 1 < p.widgets.len(), move |v| {
                    v[i].widgets.swap(j, j + 1)
                });
                self.button(&row, "Remove widget", true, move |v| {
                    v[i].widgets.remove(j);
                });
                if w.kind == Kind::Clock {
                    self.button(
                        &row,
                        if w.hour12 {
                            "Use 24-hour clock"
                        } else {
                            "Use 12-hour clock"
                        },
                        true,
                        move |v| v[i].widgets[j].hour12 = !v[i].widgets[j].hour12,
                    );
                }
            }
            for k in Kind::ALL
                .into_iter()
                .filter(|k| !p.widgets.iter().any(|w| w.kind == *k))
            {
                self.button(&content, &format!("Add {}", k.label()), true, move |v| {
                    let mut widget = Widget::new(k);
                    let base = widget.id.clone();
                    for suffix in 1.. {
                        if !v[i].widgets.iter().any(|w| w.id == widget.id) {
                            break;
                        }
                        widget.id = format!("{base}-{suffix}");
                    }
                    v[i].widgets.push(widget);
                });
            }
        }
    }
}

fn patch(doc: &mut DocumentMut, layout: &[Panel]) -> Result<(), String> {
    let text = aurora_core::panels::encode(layout).map_err(|e| e.to_string())?;
    let mut fragment = text.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    let item = fragment.remove("panels").ok_or("missing panel layout")?;
    // Inline [shell] values cannot contain an array of tables as an Item.
    if doc.get("shell").is_some_and(|i| i.is_inline_table()) {
        let shell = doc
            .remove("shell")
            .unwrap()
            .into_table()
            .map_err(|_| "invalid shell table")?;
        doc["shell"] = toml_edit::Item::Table(shell);
    }
    doc["schema_version"] = toml_edit::value(2);
    doc["shell"]["panels"] = item;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use aurora_core::config::Config;
    #[test]
    fn migrates_only_on_edit_and_round_trips() {
        for source in [
            "# keep\nmax_windows=7\n[shell]\npanel_edge='bottom'\npanel_height=43",
            "# keep\nmax_windows=7\nshell={panel_edge='bottom',panel_height=43}",
        ] {
            let config = Config::parse(source).unwrap();
            let mut layout = config.shell.panel_layout();
            layout[0].locked = true;
            let mut d = source.parse().unwrap();
            patch(&mut d, &layout).unwrap();
            let text = d.to_string();
            assert!(text.contains("# keep"));
            let c = Config::parse(&text).unwrap();
            assert_eq!(c.schema_version, 2);
            assert_eq!(c.max_windows, 7);
            assert_eq!(c.shell.panels.as_ref(), Some(&layout));
            assert_eq!(layout[0].thickness, 43);
            assert_eq!(layout[0].edge, Edge::Bottom);
            patch(&mut d, &[]).unwrap();
            assert!(Config::parse(&d.to_string())
                .unwrap()
                .shell
                .panel_layout()
                .is_empty());
        }
    }
}
