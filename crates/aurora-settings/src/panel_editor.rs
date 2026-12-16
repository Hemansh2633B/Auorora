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
    presets: gtk::Box,
    reset: gtk::Button,
    count: gtk::Label,
    draft: RefCell<Vec<Panel>>,
    dirty: Cell<bool>,
}
impl Editor {
    fn next_panel_id(panels: &[Panel]) -> PanelId {
        let n = (1..)
            .find(|n| !panels.iter().any(|p| p.id.0 == format!("panel-{n}")))
            .unwrap();
        PanelId(format!("panel-{n}"))
    }
    pub fn new(host: &gtk::Box) -> Rc<Self> {
        let hint = gtk::Label::new(Some(
            "Save to apply to the default profile in either shell. Reload discards edits.",
        ));
        hint.set_wrap(true);
        let count = gtk::Label::new(None);
        let presets = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let reset = gtk::Button::with_label("Restore default panels");
        let cards = gtk::Box::new(gtk::Orientation::Vertical, 8);
        host.append(&hint);
        host.append(&count);
        host.append(&presets);
        host.append(&reset);
        host.append(&cards);
        let editor = Rc::new(Self {
            host: cards,
            presets,
            reset,
            count,
            draft: Default::default(),
            dirty: Cell::new(false),
        });
        editor.presets.set_sensitive(false);
        editor.reset.set_sensitive(false);
        for (label, preset) in [
            ("Add panel", PanelPreset::Standard),
            ("Add empty panel", PanelPreset::Empty),
            ("Add floating dock", PanelPreset::Dock),
            ("Add quick-access panel", PanelPreset::QuickAccess),
        ] {
            editor.button(&editor.presets, label, true, move |v| {
                v.push(preset.instantiate(Self::next_panel_id(v)));
            });
        }
        editor.bind(&editor.reset, |v| *v = vec![Panel::default()]);
        editor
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
    ) -> gtk::Button {
        let b = gtk::Button::with_label(label);
        b.set_sensitive(enabled);
        row.append(&b);
        self.bind(&b, f);
        b
    }
    fn bind(self: &Rc<Self>, b: &gtk::Button, f: impl Fn(&mut Vec<Panel>) + 'static) {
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
        self.render_focus(None);
    }
    fn render_focus(self: &Rc<Self>, focus: Option<(&PanelId, &str)>) {
        while let Some(w) = self.host.first_child() {
            self.host.remove(&w)
        }
        let draft = self.draft.borrow();
        self.count
            .set_text(&format!("Panels in draft: {}", draft.len()));
        self.presets.set_sensitive(draft.len() < 8);
        self.reset.set_sensitive(!draft.iter().any(|p| p.locked));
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
            self.button(&content, "Duplicate panel", draft.len() < 8, move |v| {
                let mut copy = v[i].clone();
                copy.id = Self::next_panel_id(v);
                v.insert(i + 1, copy);
            });
            self.button(
                &content,
                "Move panel earlier",
                i > 0 && !draft[i.saturating_sub(1)].locked,
                move |v| v.swap(i, i - 1),
            );
            self.button(
                &content,
                "Move panel later",
                draft.get(i + 1).is_some_and(|p| !p.locked),
                move |v| v.swap(i, i + 1),
            );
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
                let alternatives: Vec<_> = Kind::ALL
                    .into_iter()
                    .filter(|k| *k == w.kind || !p.widgets.iter().any(|other| other.kind == *k))
                    .collect();
                let combo = gtk::ComboBoxText::new();
                for kind in &alternatives {
                    combo.append_text(kind.label());
                }
                combo.set_active(
                    alternatives
                        .iter()
                        .position(|k| *k == w.kind)
                        .map(|n| n as u32),
                );
                combo.set_tooltip_text(Some("Replace widget in this position"));
                combo.update_property(&[gtk::accessible::Property::Label(&format!(
                    "{} · {} · Widget type",
                    p.id.0, w.id
                ))]);
                row.append(&combo);
                if focus == Some((&p.id, w.id.as_str())) {
                    combo.grab_focus();
                }
                let panel = p.id.clone();
                let id = w.id.clone();
                let weak = Rc::downgrade(self);
                combo.connect_changed(move |c| {
                    let (Some(e), Some(n)) = (weak.upgrade(), c.active()) else {
                        return;
                    };
                    let Some(kind) = alternatives.get(n as usize).copied() else {
                        return;
                    };
                    let replaced = e
                        .draft
                        .borrow_mut()
                        .iter_mut()
                        .find(|p| p.id == panel)
                        .is_some_and(|p| p.replace_widget(&id, kind).is_ok());
                    if replaced {
                        e.dirty.set(true);
                        e.render_focus(Some((&panel, &id)));
                    }
                });
                self.button(&row, "Earlier", j > 0, move |v| v[i].widgets.swap(j, j - 1));
                self.button(&row, "Later", j + 1 < p.widgets.len(), move |v| {
                    v[i].widgets.swap(j, j + 1)
                });
                self.button(&row, "Remove widget", true, move |v| {
                    v[i].widgets.remove(j);
                });
                if w.kind == Kind::Pager {
                    self.button(
                        &row,
                        if w.pager.numbers_only {
                            "Show workspace names"
                        } else {
                            "Show workspace numbers only"
                        },
                        true,
                        move |v| {
                            let p = &mut v[i].widgets[j].pager;
                            p.numbers_only = !p.numbers_only;
                        },
                    );
                    self.button(
                        &row,
                        if w.pager.wrap_scroll {
                            "Stop scrolling at workspace edges"
                        } else {
                            "Wrap workspace scrolling"
                        },
                        true,
                        move |v| {
                            let p = &mut v[i].widgets[j].pager;
                            p.wrap_scroll = !p.wrap_scroll;
                        },
                    );
                }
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
            let search = gtk::SearchEntry::new();
            search.set_placeholder_text(Some("Find a widget to add…"));
            self.field(&content, i, "Available widgets", &search);
            let mut catalog = Vec::new();
            for k in Kind::ALL
                .into_iter()
                .filter(|k| !p.widgets.iter().any(|w| w.kind == *k))
            {
                let b = self.button(&content, &format!("Add {}", k.label()), true, move |v| {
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
                b.set_tooltip_text(Some(k.metadata().description));
                catalog.push((k, b));
            }
            let empty = gtk::Label::new(Some("No available widgets match"));
            content.append(&empty);
            empty.set_visible(catalog.is_empty());
            search.connect_search_changed(move |e| {
                let mut any = false;
                for (kind, b) in &catalog {
                    let found = aurora_core::settings_catalog::matches(
                        kind.label(),
                        kind.metadata().description,
                        &e.text(),
                    );
                    b.set_visible(found);
                    any |= found;
                }
                empty.set_visible(!any);
            });
        }
    }
}

fn patch(doc: &mut DocumentMut, layout: &[Panel]) -> Result<(), String> {
    let text = aurora_core::panels::encode(layout).map_err(|e| e.to_string())?;
    let mut fragment = text.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    let item = fragment.remove("panels").ok_or("missing panel layout")?;
    // Inline [shell] values cannot contain an array of tables as an Item.
    if !doc.contains_key("shell") {
        // Indexing a missing parent synthesizes an inline table in toml_edit,
        // which cannot hold the [[shell.panels]] array-of-tables item.
        doc["shell"] = toml_edit::Item::Table(toml_edit::Table::new());
    } else if doc.get("shell").is_some_and(|i| i.is_inline_table()) {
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
    #[ignore = "requires a graphical display; run by test-settings.sh on private Xvfb"]
    fn widget_alternative_changes_staged_profile_only() {
        gtk::init().unwrap();
        let host = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let editor = Editor::new(&host);
        let widget = Widget {
            id: "meeting".into(),
            hour12: true,
            ..Widget::new(Kind::Clock)
        };
        editor.load(vec![Panel {
            widgets: vec![widget],
            ..Default::default()
        }]);
        let mut document = "# untouched\nmax_windows=4".parse::<DocumentMut>().unwrap();
        let original = document.to_string();
        editor.apply(&mut document).unwrap();
        assert_eq!(document.to_string(), original);
        fn find(w: &gtk::Widget) -> Option<gtk::ComboBoxText> {
            if let Some(c) = w.downcast_ref::<gtk::ComboBoxText>() {
                if c.active_text().as_deref() == Some("Clock") {
                    return Some(c.clone());
                }
            }
            let mut next = w.first_child();
            while let Some(child) = next {
                if let Some(c) = find(&child) {
                    return Some(c);
                }
                next = child.next_sibling();
            }
            None
        }
        let combo = find(host.upcast_ref()).expect("clock alternative selector");
        combo.set_active(Some(0)); // Launcher is available in a clock-only panel.
        assert_eq!(document.to_string(), original);
        editor.apply(&mut document).unwrap();
        let layout = Config::parse(&document.to_string())
            .unwrap()
            .shell
            .panel_layout();
        assert_eq!(layout[0].widgets.len(), 1);
        assert_eq!(layout[0].widgets[0].id, "meeting");
        assert_eq!(layout[0].widgets[0].kind, Kind::Launcher);
        assert!(!layout[0].widgets[0].hour12);
    }
    #[test]
    fn first_panel_edit_creates_a_table_in_a_minimal_profile() {
        let mut doc: DocumentMut = "# user setting\nmax_windows=4".parse().unwrap();
        let layouts = [
            PanelPreset::Empty.instantiate(PanelId("empty".into())),
            PanelPreset::Dock.instantiate(PanelId("dock".into())),
        ];
        patch(&mut doc, &layouts).unwrap();
        let text = doc.to_string();
        assert!(text.contains("# user setting"));
        let cfg = Config::parse(&text).unwrap();
        assert_eq!(cfg.max_windows, 4);
        assert_eq!(cfg.shell.panel_layout(), layouts);
    }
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
