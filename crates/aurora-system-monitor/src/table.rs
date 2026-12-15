//! One in-flight sort/filter worker. Refreshing controls also works while sampling is paused.
use super::*;
use std::sync::Arc;
pub(super) struct Table {
    source: RefCell<Arc<Vec<Proc>>>,
    running: Cell<bool>,
    revision: Cell<u64>,
    list: gtk::ListBox,
    rows: Rc<RefCell<Vec<Proc>>>,
    search: gtk::SearchEntry,
    order: gtk::ComboBoxText,
    mine: gtk::CheckButton,
}
impl Table {
    pub(super) fn new(
        list: gtk::ListBox,
        rows: Rc<RefCell<Vec<Proc>>>,
        search: gtk::SearchEntry,
        order: gtk::ComboBoxText,
        mine: gtk::CheckButton,
    ) -> Rc<Self> {
        let t = Rc::new(Self {
            source: Default::default(),
            running: Default::default(),
            revision: Default::default(),
            list,
            rows,
            search,
            order,
            mine,
        });
        let weak = Rc::downgrade(&t);
        t.search.connect_search_changed(move |_| {
            if let Some(t) = weak.upgrade() {
                t.update()
            }
        });
        let weak = Rc::downgrade(&t);
        t.order.connect_changed(move |_| {
            if let Some(t) = weak.upgrade() {
                t.update()
            }
        });
        let weak = Rc::downgrade(&t);
        t.mine.connect_toggled(move |_| {
            if let Some(t) = weak.upgrade() {
                t.update()
            }
        });
        t
    }
    pub(super) fn replace(self: &Rc<Self>, new: Vec<Proc>) {
        self.source.replace(Arc::new(new));
        self.update()
    }
    fn update(self: &Rc<Self>) {
        self.revision.set(self.revision.get().wrapping_add(1));
        if self.running.replace(true) {
            return;
        }
        let t = self.clone();
        glib::spawn_future_local(async move {
            loop {
                let generation = t.revision.get();
                let data = t.source.borrow().clone();
                let q = t.search.text().to_lowercase();
                let order = t.order.active();
                let uid = t
                    .mine
                    .is_active()
                    .then(|| rustix::process::getuid().as_raw());
                let result = gio::spawn_blocking(move || matching(&data, &q, uid, order)).await;
                if generation != t.revision.get() {
                    continue;
                }
                if let Ok(processes) = result {
                    t.draw(processes)
                }
                break;
            }
            t.running.set(false);
        });
    }
    fn draw(&self, processes: Vec<Proc>) {
        let _measure = profile::Scope::new("table");
        let list = &self.list;
        let rows = &self.rows;
        let key = list.selected_row().and_then(|r| {
            rows.borrow()
                .get(r.index() as usize)
                .map(|p| (p.pid, p.start))
        });
        while let Some(r) = list.row_at_index(processes.len() as i32) {
            list.remove(&r)
        }
        if key.is_some_and(|key| !processes.iter().any(|p| (p.pid, p.start) == key)) {
            list.unselect_all()
        }
        for (i, p) in processes.iter().enumerate() {
            // In the common static case avoid formatting a new string and copying
            // it across the GTK boundary just to find out it is unchanged.
            let unchanged = rows.borrow().get(i).is_some_and(|old| {
                (
                    old.pid, old.start, old.uid, &old.name, &old.state, old.rss, old.cpu,
                ) == (p.pid, p.start, p.uid, &p.name, &p.state, p.rss, p.cpu)
            });
            if unchanged {
                continue;
            }
            let cpu = p.cpu.map_or("—".into(), |c| format!("{c:.1}%"));
            let text = format!(
                "{:>7}   {:<20}  UID {}    {}    {cpu}    {:.1} MiB",
                p.pid,
                p.name,
                p.uid,
                p.state,
                p.rss as f64 / 1048576.
            );
            if let Some(l) = list
                .row_at_index(i as i32)
                .and_then(|r| r.child())
                .and_downcast::<gtk::Label>()
            {
                if l.text().as_str() != text {
                    l.set_text(&text)
                }
            } else {
                list.append(&gtk::Label::builder().xalign(0.).label(text).build())
            }
            if key == Some((p.pid, p.start)) {
                list.select_row(list.row_at_index(i as i32).as_ref());
            }
        }
        rows.replace(processes);
    }
}
fn matching(source: &[Proc], q: &str, uid: Option<u32>, order: Option<u32>) -> Vec<Proc> {
    let _measure = profile::Scope::new("sort");
    let mut selected: Vec<_> = source
        .iter()
        .filter(|p| {
            uid.map_or(true, |u| p.uid == u)
                && (q.is_empty() || p.name.to_lowercase().contains(q) || p.pid.to_string() == q)
        })
        .collect();
    match order {
        Some(1) => selected.sort_by_key(|p| std::cmp::Reverse(p.rss)),
        Some(2) => selected.sort_by_key(|p| p.pid),
        Some(3) => selected.sort_by(|a, b| a.name.cmp(&b.name)),
        _ => selected.sort_by(|a, b| b.cpu.unwrap_or(0.).total_cmp(&a.cpu.unwrap_or(0.))),
    }
    selected.into_iter().take(256).cloned().collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pid_filter_owner_sort_and_cap() {
        let data: Vec<_> = (1..=300)
            .map(|pid| Proc {
                pid,
                start: 1,
                uid: (pid % 2) as u32,
                name: "test".into(),
                rss: pid as u64,
                state: "S".into(),
                ticks: 1,
                cpu: None,
            })
            .collect();
        assert_eq!(matching(&data, "", None, Some(2)).len(), 256);
        assert_eq!(matching(&data, "test", Some(1), Some(1))[0].pid, 299);
        assert!(matching(&data, "299", Some(0), Some(2)).is_empty());
        assert_eq!(matching(&data, "299", None, None)[0].pid, 299);
    }
}
