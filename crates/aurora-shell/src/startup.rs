//! One outstanding request, bound to the launcher's Return key event. A slow
//! compositor cannot block dispatch. Never put a bearer token in argv or logs.
use super::*;
use smithay_client_toolkit::reexports::protocols::xdg::activation::v1::client::{
    xdg_activation_token_v1 as token, xdg_activation_v1 as activation,
};
use std::time::Instant;
use wayland_client::{delegate_noop, Dispatch};

pub(super) struct Pending {
    token: token::XdgActivationTokenV1,
    id: String,
    deadline: Instant,
    output: u64,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.token.destroy();
    }
}
impl Shell {
    pub(super) fn request_launch(&mut self, index: usize, serial: u32, qh: &QueueHandle<Self>) {
        if self.pending.is_some() {
            return;
        }
        let app = &self.apps[index];
        if app.startup_notify {
            if let (Some(global), Some(seat), Some(pane)) = (
                &self.activation,
                &self.keyboard_seat,
                self.panes
                    .iter()
                    .find(|p| p.kind == Kind::Launcher && self.id(&p.out) == Some(self.launcher)),
            ) {
                let token = global.get_activation_token(qh, ());
                token.set_serial(serial, seat);
                token.set_surface(pane.role.wl_surface());
                token.set_app_id(app.id.trim_end_matches(".desktop").into());
                token.commit();
                self.pending = Some(Pending {
                    token,
                    id: app.id.clone(),
                    output: self.launcher,
                    deadline: Instant::now() + Duration::from_millis(350),
                });
                return;
            }
        }
        self.launch_selected(&self.apps[index].id.clone(), None);
    }
    fn launch_selected(&mut self, id: &str, grant: Option<&str>) {
        let Some(app) = self.apps.iter().find(|a| a.id == id) else {
            self.error = Some("Application was removed".into());
            return;
        };
        match app.launch_with_token(&[], grant) {
            Ok(child) => {
                self.children.push(child);
                self.send("1 launcher 0".into());
            }
            Err(_) => self.error = Some("Could not start registered application".into()),
        }
        self.invalidate(Kind::Launcher);
    }
    fn finish_request(&mut self, grant: Option<&str>) {
        if let Some(pending) = self.pending.take() {
            if pending.output == self.launcher && self.children.len() < 64 {
                self.launch_selected(
                    &pending.id,
                    grant.filter(|s| {
                        !s.is_empty()
                            && s.len() <= 4096
                            && !s.contains('\0')
                            && Instant::now() < pending.deadline
                    }),
                );
            }
        }
    }
    pub(super) fn launch_wait(&mut self, idle: Duration) -> Duration {
        if let Some(p) = &self.pending {
            let left = p.deadline.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                return idle.min(left);
            }
            self.finish_request(None);
        }
        idle
    }
}
delegate_noop!(Shell: ignore activation::XdgActivationV1);
impl Dispatch<token::XdgActivationTokenV1, ()> for Shell {
    fn event(
        state: &mut Self,
        obj: &token::XdgActivationTokenV1,
        event: token::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.pending.as_ref().is_some_and(|p| &p.token == obj) {
            if let token::Event::Done { token } = event {
                state.finish_request(Some(&token));
            }
        }
    }
}
