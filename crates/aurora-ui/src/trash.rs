//! Read only the top level of the GIO trash provider. Never traverse a trashed directory.
use gtk::{gio, glib, prelude::*};

pub const LIMIT: usize = 256;
/// Returns the number delivered and whether more items exist. A provider failure
/// is never an empty listing. Count-only consumers do not need display names.
pub async fn listing(
    display_names: bool,
    mut visit: impl FnMut(&gio::FileEnumerator, &gio::FileInfo),
) -> Result<(usize, bool), glib::Error> {
    let attributes = if display_names {
        "standard::name,standard::display-name"
    } else {
        "standard::type"
    };
    let it = gio::File::for_uri("trash:///")
        .enumerate_children_future(
            attributes,
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            glib::Priority::DEFAULT_IDLE,
        )
        .await?;
    let mut count = 0;
    loop {
        let batch = it
            .next_files_future(32, glib::Priority::DEFAULT_IDLE)
            .await?;
        if batch.is_empty() {
            return Ok((count, false));
        }
        for info in batch {
            if count == LIMIT {
                return Ok((count, true));
            }
            visit(&it, &info);
            count += 1;
        }
    }
}
