//! Search-only supplement from locally installed AppStream metainfo. Never
//! treat a component id, URL, launchable or provided binary as a command.
use quick_xml::{events::Event, Reader};
use std::{fs, io::Read, path::Path};
pub fn terms(path: &Path, desktop_id: &str, budget: &mut usize) -> Option<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = fs::OpenOptions::new()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(path)
        .ok()?;
    let m = f.metadata().ok()?;
    let size = usize::try_from(m.len()).ok()?;
    if !m.is_file() || size > 262144 || size > *budget {
        return None;
    }
    let mut xml = String::new();
    f.take(size as u64 + 1).read_to_string(&mut xml).ok()?;
    *budget = budget.saturating_sub(xml.len());
    if xml.len() > size {
        return None;
    }
    parse(&xml, desktop_id)
}
fn parse(xml: &str, id: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let mut path = Vec::new();
    let mut matches = false;
    let mut terms = String::new();
    let mut desktop = false;
    loop {
        match reader.read_event().ok()? {
            Event::Start(e) => {
                if path.len() >= 32 {
                    return None;
                }
                path.push(e.name().as_ref().to_vec());
                desktop = e.name().as_ref() == b"launchable"
                    && e.attributes()
                        .flatten()
                        .any(|a| a.key.as_ref() == b"type" && a.value.as_ref() == b"desktop-id");
            }
            Event::End(_) => {
                path.pop()?;
                desktop = false;
            }
            Event::Text(t) if path.first().is_some_and(|p| p == b"component") => {
                let text = std::str::from_utf8(t.as_ref()).ok()?.trim();
                let leaf = path.last()?.as_slice();
                if path.len() == 2
                    && ((leaf == b"id" && Some(text) == id.strip_suffix(".desktop"))
                        || (desktop && text == id))
                {
                    matches = true;
                }
                if terms.len() + text.len() < 4096
                    && ((path.len() == 2 && matches!(leaf, b"name" | b"summary"))
                        || (path.len() == 3
                            && ((path[1] == b"keywords" && leaf == b"keyword")
                                || (path[1] == b"provides" && matches!(leaf, b"id" | b"binary")))))
                {
                    terms.push(' ');
                    terms.push_str(text);
                }
            }
            Event::DocType(_) => return None,
            Event::Eof => break,
            _ => (),
        }
    }
    (matches && path.is_empty()).then(|| terms.to_lowercase())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linked_component_only() {
        let xml="<component><id>example.Editor</id><summary>Edit documents</summary><provides><binary>oldedit</binary></provides><url>never-index.invalid</url></component>";
        assert_eq!(
            parse(xml, "example.Editor.desktop").as_deref(),
            Some(" edit documents oldedit")
        );
        assert!(parse(xml, "other.desktop").is_none());
    }
}
