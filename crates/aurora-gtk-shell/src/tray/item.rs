use super::{owner, WATCH};
use gtk::{gdk, gio, glib, prelude::*};
use std::rc::Rc;
const ITEM: &str = "org.kde.StatusNotifierItem";
const PROPS: &str = "org.freedesktop.DBus.Properties";
const MENU: &str = "com.canonical.dbusmenu";
pub(super) struct Peer {
    pub busy: std::cell::Cell<bool>,
    pub bus: gio::DBusConnection,
    pub watcher: String,
    pub service: String,
    pub peer: String,
    pub path: String,
    pub registration: String,
}
impl Peer {
    async fn call(
        &self,
        path: &str,
        iface: &str,
        method: &str,
        args: Option<&glib::Variant>,
    ) -> Option<glib::Variant> {
        self.bus
            .call_future(
                Some(&self.peer),
                path,
                iface,
                method,
                args,
                None,
                gio::DBusCallFlags::NO_AUTO_START,
                1200,
            )
            .await
            .ok()
    }
    async fn current(&self) -> bool {
        if owner(&self.bus, WATCH).await.as_ref() != Some(&self.watcher)
            || owner(&self.bus, &self.service).await.as_ref() != Some(&self.peer)
        {
            return false;
        }
        super::registered(&self.bus, &self.watcher)
            .await
            .is_some_and(|v| v.iter().any(|s| s == &self.registration))
    }
    fn invoke(self: &Rc<Self>, method: &'static str, args: glib::Variant) {
        if self.busy.replace(true) {
            return;
        }
        let p = self.clone();
        glib::spawn_future_local(async move {
            if p.current().await {
                p.call(&p.path, ITEM, method, Some(&args)).await;
            }
            p.busy.set(false);
        });
    }
    pub(super) async fn row(self: &Rc<Self>) -> Option<gtk::Box> {
        let result = self
            .call(&self.path, PROPS, "GetAll", Some(&(ITEM,).to_variant()))
            .await?;
        if result.type_().as_str() != "(a{sv})" || result.size() > 2 * 1024 * 1024 {
            return None;
        }
        let dict = glib::VariantDict::new(Some(&result.child_value(0)));
        let text = |k| {
            dict.lookup::<String>(k)
                .ok()
                .flatten()
                .filter(|s| s.len() <= 256)
                .unwrap_or_default()
        };
        let status = text("Status");
        let title = text("Title");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 3);
        let name = if title.is_empty() {
            &self.service
        } else {
            &title
        };
        let b = gtk::Button::new();
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let attention = status == "NeedsAttention";
        let mut icon = text(if attention {
            "AttentionIconName"
        } else {
            "IconName"
        });
        if icon.is_empty() {
            icon = text("IconName");
        }
        let image = if !icon.is_empty() && !icon.contains('/') {
            gtk::Image::from_icon_name(&icon)
        } else if let Some(t) = pixmap(
            &dict,
            if attention {
                "AttentionIconPixmap"
            } else {
                "IconPixmap"
            },
        ) {
            gtk::Image::from_paintable(Some(&t))
        } else {
            gtk::Image::from_icon_name("application-x-executable-symbolic")
        };
        image.set_pixel_size(20);
        content.append(&image);
        let label = gtk::Label::new(Some(name));
        label.set_max_width_chars(28);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        content.append(&label);
        b.set_child(Some(&content));
        b.update_property(&[gtk::accessible::Property::Label(name)]);
        let tip = dict
            .lookup_value("ToolTip", None)
            .filter(|v| v.type_().as_str() == "(sa(iiay)ss)" && v.size() < 65536)
            .and_then(|v| v.child_value(3).get::<String>())
            .filter(|s| !s.is_empty() && s.len() < 1024);
        b.set_tooltip_text(tip.as_deref().or(Some(&status)));
        if attention {
            b.add_css_class("suggested-action");
        }
        if status == "Passive" {
            b.add_css_class("dim-label");
        }
        let menu_path = dict
            .lookup_value("Menu", None)
            .filter(|v| v.type_().as_str() == "o")
            .and_then(|v| v.str().map(str::to_owned))
            .filter(|s| s != "/" && s.len() < 512);
        let local_menu = menu_path.map(|path| menu_button(self, path));
        let is_menu = dict
            .lookup::<bool>("ItemIsMenu")
            .ok()
            .flatten()
            .unwrap_or(false);
        let p = self.clone();
        let mb = local_menu.clone();
        b.connect_clicked(move |_| {
            if is_menu {
                if let Some(m) = &mb {
                    m.popup();
                } else {
                    p.invoke("ContextMenu", (0i32, 0i32).to_variant());
                }
            } else {
                p.invoke("Activate", (0i32, 0i32).to_variant());
            }
        });
        for (button, method) in [(2, "SecondaryActivate"), (3, "ContextMenu")] {
            let g = gtk::GestureClick::new();
            g.set_button(button);
            let p = self.clone();
            let mb = local_menu.clone();
            g.connect_released(move |_, _, _, _| {
                if button == 3 {
                    if let Some(m) = &mb {
                        m.popup();
                        return;
                    }
                }
                p.invoke(method, (0i32, 0i32).to_variant());
            });
            b.add_controller(g);
        }
        let scroll = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::BOTH_AXES | gtk::EventControllerScrollFlags::DISCRETE,
        );
        let p = self.clone();
        scroll.connect_scroll(move |_, dx, dy| {
            let (n, o) = if dx.abs() > dy.abs() {
                (dx, "horizontal")
            } else {
                (dy, "vertical")
            };
            if n != 0. {
                p.invoke("Scroll", ((-n.signum() as i32) * 120, o).to_variant());
            }
            glib::Propagation::Stop
        });
        b.add_controller(scroll);
        row.append(&b);
        if let Some(m) = local_menu {
            row.append(&m);
        }
        Some(row)
    }
}
fn pixmap(d: &glib::VariantDict, k: &str) -> Option<gdk::MemoryTexture> {
    let v = d.lookup_value(k, None)?;
    if v.size() > 1024 * 1024 || v.type_().as_str() != "a(iiay)" {
        return None;
    }
    let (w, h, mut bytes) = v
        .get::<Vec<(i32, i32, Vec<u8>)>>()?
        .into_iter()
        .take(16)
        .filter(|(w, h, data)| {
            (1..=256).contains(w) && (1..=256).contains(h) && data.len() == (*w * *h * 4) as usize
        })
        .min_by_key(|(w, h, _)| w.abs_diff(24) + h.abs_diff(24))?;
    for px in bytes.chunks_exact_mut(4) {
        px.rotate_left(1);
    }
    Some(gdk::MemoryTexture::new(
        w,
        h,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(bytes),
        w as usize * 4,
    ))
}
fn menu_button(peer: &Rc<Peer>, path: String) -> gtk::MenuButton {
    let button = gtk::MenuButton::builder().label("Menu").build();
    let pop = gtk::Popover::new();
    let p = peer.clone();
    pop.connect_map(move |pop| {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
        pop.set_child(Some(&body));
        let (p, path) = (p.clone(), path.clone());
        glib::spawn_future_local(async move {
            if !p.current().await {
                return;
            }
            p.call(&path, MENU, "AboutToShow", Some(&(0i32,).to_variant()))
                .await;
            let fields = ["label", "enabled", "visible", "type", "toggle-state"];
            let r = p
                .call(
                    &path,
                    MENU,
                    "GetLayout",
                    Some(&(0i32, 2i32, fields.to_vec()).to_variant()),
                )
                .await;
            let mut budget = 64;
            if let Some(v) =
                r.filter(|v| v.type_().as_str() == "(u(ia{sv}av))" && v.size() <= 65536)
            {
                menu_rows(&body, &p, &path, &v.child_value(1), 0, &mut budget);
            }
            if body.first_child().is_none() {
                body.append(&gtk::Label::new(Some("No available menu actions")));
            }
        });
    });
    button.set_popover(Some(&pop));
    button
}
fn menu_rows(
    body: &gtk::Box,
    p: &Rc<Peer>,
    path: &str,
    node: &glib::Variant,
    depth: usize,
    budget: &mut usize,
) {
    if depth > 2 || *budget == 0 || node.type_().as_str() != "(ia{sv}av)" {
        return;
    }
    *budget -= 1;
    let props = glib::VariantDict::new(Some(&node.child_value(1)));
    if props.lookup::<bool>("visible").ok().flatten() == Some(false) {
        return;
    }
    let children = node.child_value(2);
    if depth != 0 {
        if props.lookup::<String>("type").ok().flatten().as_deref() == Some("separator") {
            body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            return;
        }
        let label = props
            .lookup::<String>("label")
            .ok()
            .flatten()
            .unwrap_or_default();
        if label.len() > 512 {
            return;
        }
        let b = gtk::Button::with_label(&label);
        b.set_margin_start((depth as i32 - 1) * 12);
        b.set_sensitive(
            children.n_children() == 0
                && props.lookup::<bool>("enabled").ok().flatten() != Some(false),
        );
        let id = node.child_value(0).get::<i32>().unwrap();
        let (p, path) = (p.clone(), path.to_owned());
        b.connect_clicked(move |_| {
            let (p, path) = (p.clone(), path.clone());
            glib::spawn_future_local(async move {
                if p.current().await {
                    p.call(
                        &path,
                        MENU,
                        "Event",
                        Some(&(id, "clicked", 0i32.to_variant(), 0u32).to_variant()),
                    )
                    .await;
                }
            });
        });
        body.append(&b);
    }
    for child in children.iter().take(*budget) {
        if let Some(n) = child.as_variant() {
            menu_rows(body, p, path, &n, depth + 1, budget);
        }
    }
}
