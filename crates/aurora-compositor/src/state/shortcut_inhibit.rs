//! Only the shipped Settings process can request a recording surface. Authority
//! is based on peer credentials and the executable inode, never app_id/title.
use super::*;
use smithay::wayland::keyboard_shortcuts_inhibit::{
    KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitor,
};
impl KeyboardShortcutsInhibitHandler for AppState {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.shortcut_inhibit
    }
    fn new_inhibitor(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        use std::os::unix::fs::MetadataExt;
        let Some(cred) = inhibitor
            .wl_surface()
            .client()
            .and_then(|c| c.get_credentials(&self.display_handle).ok())
        else {
            return;
        };
        let expected = if cfg!(debug_assertions) {
            std::env::current_exe()
                .ok()
                .map(|p| p.with_file_name("aurora-settings"))
        } else {
            Some("/usr/libexec/aurora/aurora-settings".into())
        };
        if let (Some(a), Ok(b)) = (
            expected.and_then(|p| p.metadata().ok()),
            std::fs::metadata(format!("/proc/{}/exe", cred.pid)),
        ) {
            if (a.dev(), a.ino()) == (b.dev(), b.ino()) {
                inhibitor.activate();
            }
        }
    }
}
smithay::delegate_keyboard_shortcuts_inhibit!(AppState);
