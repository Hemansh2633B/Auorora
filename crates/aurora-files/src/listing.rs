//! Filter and sort a bounded, immutable GIO snapshot away from GTK. Only the
//! requested page (not a clone of every name and path) comes back for display.
use super::{Item, PAGE};
use gtk::prelude::*;
use std::collections::HashSet;
use std::path::PathBuf;
pub(super) struct Page {
    pub rows: Vec<Item>,
    pub number: usize,
    pub count: usize,
}
pub(super) fn page(
    items: &[Item],
    query: &str,
    hidden: bool,
    size: bool,
    number: usize,
    reveal: &HashSet<PathBuf>,
) -> Page {
    let mut matched: Vec<_> = items
        .iter()
        .filter(|i| (hidden || !i.hidden) && i.name.to_lowercase().contains(query))
        .collect();
    matched.sort_unstable_by(|a, b| {
        b.dir
            .cmp(&a.dir)
            .then_with(|| {
                if size {
                    b.bytes.cmp(&a.bytes)
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .then_with(|| a.name.cmp(&b.name))
    });
    let count = matched.len();
    let number = if reveal.is_empty() {
        None
    } else {
        matched
            .iter()
            .position(|i| i.file.path().is_some_and(|p| reveal.contains(&p)))
            .map(|i| i / PAGE)
    }
    .unwrap_or(number)
    .min(count.saturating_sub(1) / PAGE);
    Page {
        rows: matched
            .into_iter()
            .skip(number * PAGE)
            .take(PAGE)
            .cloned()
            .collect(),
        number,
        count,
    }
}
