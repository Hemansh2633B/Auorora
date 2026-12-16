//! Read-only fixed-size summaries from a child process; never share compositor control or device fds.
use super::{Kind, Shell};
use aurora_shell_common::status::{self, Watch};
use smithay_client_toolkit::reexports::calloop::{
    generic::Generic, Interest, LoopHandle, Mode, PostAction,
};
use std::io;
pub(super) fn settings_program() -> &'static str {
    if status::checkout_helpers() {
        "aurora-settings" // session-private PATH contains the checkout launcher
    } else {
        "/usr/bin/aurora-settings"
    }
}
pub(super) fn start(handle: LoopHandle<'_, Shell>) -> Option<Watch> {
    let (watch, mut feed) = status::start()?;
    let fd = feed.socket().try_clone().ok()?;
    handle
        .insert_source(
            Generic::new(fd, Interest::READ, Mode::Level),
            move |_, _, s| {
                match feed.receive() {
                    Ok(Some(text)) if text != s.status => {
                        s.status = text;
                        s.invalidate(Kind::Panel);
                    }
                    Ok(_) => (),
                    Err(_) => {
                        s.status.clear();
                        s.invalidate(Kind::Panel);
                        return Ok(PostAction::Remove);
                    }
                }
                Ok::<_, io::Error>(PostAction::Continue)
            },
        )
        .ok()?;
    Some(watch)
}
