//! Interoperable URI-list clipboard. Only a still-owned local offer can request
//! a move; other clients' clipboard bytes are never interpreted as cut flags.
use super::*;
use gtk::gdk;
const MIME: &str = "text/uri-list";
const LIMIT: usize = 65536;
struct Offer {
    provider: glib::WeakRef<gdk::ContentProvider>,
    paths: Vec<PathBuf>,
    cut: bool,
}
thread_local! {static OFFER:RefCell<Option<Offer>>=const {RefCell::new(None)};}
pub(super) fn write(board: &gdk::Clipboard, paths: Vec<PathBuf>, cut: bool) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Select files first".into());
    }
    let uris = paths
        .iter()
        .map(|p| gio::File::for_path(p).uri().to_string())
        .collect::<Vec<_>>()
        .join("\r\n");
    if uris.len() > LIMIT {
        return Err("Selection exceeds clipboard limit".into());
    }
    let provider =
        gdk::ContentProvider::for_bytes(MIME, &glib::Bytes::from_owned(uris.into_bytes()));
    board
        .set_content(Some(&provider))
        .map_err(|e| e.to_string())?;
    OFFER.with_borrow_mut(|o| {
        *o = Some(Offer {
            provider: provider.downgrade(),
            paths,
            cut,
        })
    });
    Ok(())
}
fn parse(data: &[u8]) -> Result<Vec<PathBuf>, String> {
    if data.len() > LIMIT {
        return Err("Clipboard exceeds limit".into());
    }
    let mut out = vec![];
    for line in std::str::from_utf8(data)
        .map_err(|_| "Invalid URI list")?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if out.len() == 256
            || !line.starts_with("file:///")
            || line.bytes().any(|b| b.is_ascii_control())
        {
            return Err("Expected up to 256 local file URIs".into());
        }
        out.push(
            gio::File::for_uri(line)
                .path()
                .filter(|p| p.is_absolute() && p.file_name().is_some())
                .ok_or("Invalid local file")?,
        )
    }
    if out.is_empty() {
        return Err("No files on clipboard".into());
    }
    Ok(out)
}
pub(super) async fn read(board: &gdk::Clipboard) -> Result<(bool, Vec<PathBuf>), String> {
    if let Some(v) = OFFER.with_borrow(|o| {
        let offer = o.as_ref()?;
        let provider = offer.provider.upgrade()?;
        (board.content().as_ref() == Some(&provider)).then(|| (offer.cut, offer.paths.clone()))
    }) {
        return Ok(v);
    }
    let (stream, _) = board
        .read_future(&[MIME], glib::Priority::DEFAULT)
        .await
        .map_err(|_| "No file URI list on clipboard")?;
    let mut data = Vec::new();
    loop {
        let bytes = stream
            .read_bytes_future(4096, glib::Priority::DEFAULT)
            .await
            .map_err(|e| e.to_string())?;
        if bytes.is_empty() {
            break;
        }
        if data.len() + bytes.len() > LIMIT {
            return Err("Clipboard exceeds limit".into());
        }
        data.extend_from_slice(&bytes)
    }
    Ok((false, parse(&data)?))
}
pub(super) fn consume_cut(board: &gdk::Clipboard) {
    OFFER.with_borrow_mut(|o| {
        if o.as_ref().is_some_and(|offer| {
            offer.cut
                && offer
                    .provider
                    .upgrade()
                    .is_some_and(|p| Some(p) == board.content())
        }) {
            *o = None;
            let _ = board.set_content(gdk::ContentProvider::NONE);
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_bounded_local_uri_lists() {
        assert_eq!(
            parse(b"#comment\r\nfile:///tmp/A%20B\r\n").unwrap(),
            [PathBuf::from("/tmp/A B")]
        );
        for bad in [
            "/etc",
            "file://host/other",
            "https://host/",
            "file:///",
            "file:///tmp/a\ncut",
        ] {
            assert!(parse(bad.as_bytes()).is_err())
        }
        assert!(parse(&[0; LIMIT + 1]).is_err());
    }
}
