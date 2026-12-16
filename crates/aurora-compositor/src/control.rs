//! V1 local desktop session channel. One subscribed peer in the private runtime
//! directory; datagrams preserve message boundaries and require no stream parser.
use crate::state::AppState;
use aurora_core::{bindings::Action, output::OutputId, workspace::WorkspaceId};
use calloop::{generic::Generic, Interest, LoopHandle, Mode, PostAction};
use smithay::utils::SERIAL_COUNTER;
use std::{
    cell::RefCell,
    fs, io,
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::UnixDatagram,
    },
    path::PathBuf,
    rc::Rc,
};
struct Subscription {
    peer: Option<PathBuf>,
    last: String,
    v2: bool,
    overview: Option<OutputId>,
}
pub struct Control {
    socket: UnixDatagram,
    path: PathBuf,
    sub: Rc<RefCell<Subscription>>,
}
impl Drop for Control {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}
impl Control {
    pub fn install(
        handle: LoopHandle<'_, AppState>,
        name: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime directory")?);
        let meta = fs::metadata(&dir)?;
        if !meta.is_dir()
            || meta.uid() != smithay::reexports::rustix::process::geteuid().as_raw()
            || meta.permissions().mode() & 0o077 != 0
        {
            return Err("control requires a private (0700) XDG_RUNTIME_DIR".into());
        }
        let path = dir.join(format!("aurora-control-{name}"));
        let socket = UnixDatagram::bind(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        socket.set_nonblocking(true)?;
        let ctl = Self {
            socket,
            path,
            sub: Rc::new(RefCell::new(Subscription {
                peer: None,
                last: String::new(),
                v2: false,
                overview: None,
            })),
        };
        let sub = ctl.sub.clone();
        let prefix = format!("{name}.shell.");
        handle.insert_source(
            Generic::new(ctl.socket.try_clone()?, Interest::READ, Mode::Level),
            move |_, sock, state| {
                let mut buf = [0u8; 129];
                for _ in 0..16 {
                    let (n, addr) = match sock.recv_from(&mut buf) {
                        Ok(v) => v,
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(e) => return Err(e),
                    };
                    if n == buf.len() {
                        continue;
                    }
                    let Some(peer) = addr.as_pathname() else {
                        continue;
                    };
                    if peer.parent() != Some(dir.as_path())
                        || !peer
                            .file_name()
                            .and_then(|s| s.to_str())
                            .and_then(|s| s.strip_prefix(&prefix))
                            .is_some_and(|n| n.parse::<u32>().is_ok())
                    {
                        continue;
                    }
                    let Ok(cmd) = std::str::from_utf8(&buf[..n]) else {
                        continue;
                    };
                    if cmd == "3 input-info" {
                        let report = state.input_report();
                        let _ = sock.send_to(report.as_bytes(), peer);
                        continue;
                    }
                    if cmd == "2 info" {
                        let info = state.session_info();
                        let _ = sock.send_to(info.as_bytes(), peer);
                        continue;
                    }
                    let mut sub = sub.borrow_mut();
                    if matches!(cmd, "1 hello" | "2 hello" | "3 hello") {
                        sub.overview = None;
                        sub.v2 = cmd != "1 hello";
                        state.panel_keyboard = None;
                        state.visual_switcher = cmd == "3 hello";
                        state.switch_direction = None;
                        sub.peer = Some(peer.to_owned());
                        sub.last.clear();
                        state.launcher = None;
                        continue;
                    }
                    if sub.peer.as_deref() != Some(peer) {
                        continue;
                    }
                    if let Some((out, id)) = cmd
                        .strip_prefix("2 action ")
                        .and_then(|s| s.split_once(' '))
                    {
                        if sub.v2
                            && out.parse::<u64>().ok().map(OutputId).is_some_and(|o| {
                                state.launcher == Some(o) && state.topology.get(o).is_ok()
                            })
                            && sub.overview.is_none()
                            && state.switch_direction.is_none()
                        {
                            if let Some((_, _, action)) = aurora_core::bindings::DESKTOP_ACTIONS
                                .iter()
                                .find(|(key, _, _)| *key == id)
                            {
                                state.launcher = None;
                                state.shortcut(*action, SERIAL_COUNTER.next_serial());
                            }
                        }
                        continue;
                    }
                    if cmd == "2 peek-desktop" && sub.v2 {
                        state.shortcut(Action::PeekDesktop, SERIAL_COUNTER.next_serial());
                        continue;
                    }
                    if cmd == "2 minimize-all" && sub.v2 {
                        state.shortcut(Action::MinimizeAll, SERIAL_COUNTER.next_serial());
                        continue;
                    }
                    if cmd == "3 dismiss-panel" && state.visual_switcher {
                        state.panel_keyboard = None;
                        continue;
                    }
                    if let Some((op, n)) =
                        cmd.strip_prefix("3 space ").and_then(|s| s.split_once(' '))
                    {
                        if state.visual_switcher && matches!(op, "add" | "remove") {
                            if let Ok(id @ 1..=9) = n.parse::<u8>() {
                                state.change_space(id, op == "add");
                            }
                        }
                        continue;
                    }
                    if let Some(out) = cmd
                        .strip_prefix("3 overview ")
                        .and_then(|s| s.parse().ok())
                        .map(OutputId)
                    {
                        if state.visual_switcher && state.topology.get(out).is_ok() {
                            state.panel_keyboard = None;
                            state.switch_direction = None;
                            sub.overview = Some(out);
                            state.launcher = Some(out);
                        }
                        continue;
                    }
                    let overview_op = cmd
                        .strip_prefix("3 visit ")
                        .and_then(|s| s.split_once(' '))
                        .and_then(|(ws, rest)| Some((WorkspaceId(ws.parse().ok()?), rest)));
                    if let Some(request) = cmd.strip_prefix("3 task ").or(overview_op.map(|p| p.1))
                    {
                        let mut fields = request.split(' ');
                        let parsed = (
                            fields
                                .next()
                                .and_then(|v| v.parse::<u64>().ok())
                                .map(OutputId),
                            fields.next().and_then(|v| v.parse::<u64>().ok()),
                            fields.next(),
                            fields.next(),
                        );
                        if let (Some(out), Some(raw), Some(op), None) = parsed {
                            let target = if let Some((ws, _)) = overview_op {
                                (sub.overview.is_some()
                                    && sub.overview == state.launcher
                                    && state.switch_direction.is_none())
                                .then(|| state.overview_target(ws, out, raw))
                                .flatten()
                            } else {
                                (state.launcher == Some(out))
                                    .then(|| state.resolve_task(out, raw))
                                    .flatten()
                            };
                            if state.visual_switcher {
                                if let Some(id) = target {
                                    let act = match op {
                                        "focus" => None,
                                        op if op.starts_with("send-")
                                            || op.starts_with("follow-") =>
                                        {
                                            let Some((kind, n)) = op.split_once('-') else {
                                                continue;
                                            };
                                            let Some(dest) = n
                                                .parse::<u8>()
                                                .ok()
                                                .map(WorkspaceId)
                                                .filter(|id| state.valid_workspace(*id))
                                            else {
                                                continue;
                                            };
                                            Some(Action::Move(dest, kind == "follow"))
                                        }
                                        "snap-left" => {
                                            Some(Action::Snap(aurora_core::snap::Snap::Left))
                                        }
                                        "snap-right" => {
                                            Some(Action::Snap(aurora_core::snap::Snap::Right))
                                        }
                                        "snap-top-left" => {
                                            Some(Action::Snap(aurora_core::snap::Snap::TopLeft))
                                        }
                                        "snap-top-right" => {
                                            Some(Action::Snap(aurora_core::snap::Snap::TopRight))
                                        }
                                        "snap-bottom-left" => {
                                            Some(Action::Snap(aurora_core::snap::Snap::BottomLeft))
                                        }
                                        "snap-bottom-right" => {
                                            Some(Action::Snap(aurora_core::snap::Snap::BottomRight))
                                        }
                                        "minimize" => Some(Action::Minimize),
                                        "maximize" => Some(Action::Maximize),
                                        "fullscreen" => Some(Action::Fullscreen),
                                        "float" => Some(Action::Float),
                                        "output" if state.topology.iter().count() > 1 => {
                                            Some(Action::MoveOutput)
                                        }
                                        _ => continue,
                                    };
                                    if let Some((ws, _)) = overview_op {
                                        state.shortcut(
                                            Action::Switch(ws),
                                            SERIAL_COUNTER.next_serial(),
                                        );
                                        let _ = state.topology.select(out);
                                    }
                                    state.shortcut(
                                        Action::Activate(id),
                                        SERIAL_COUNTER.next_serial(),
                                    );
                                    if let Some(act) = act {
                                        state.shortcut(act, SERIAL_COUNTER.next_serial());
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    if let Some((out, raw)) = cmd
                        .strip_prefix("2 focus ")
                        .and_then(|s| s.split_once(' '))
                        .and_then(|(o, w)| Some((OutputId(o.parse().ok()?), w.parse().ok()?)))
                    {
                        if sub.v2 && state.launcher == Some(out) {
                            if let Some(id) = state.resolve_task(out, raw) {
                                state.shortcut(Action::Activate(id), SERIAL_COUNTER.next_serial());
                            }
                        }
                        continue;
                    }
                    if let Some(id) = cmd.strip_prefix("2 cycle ").and_then(|s| s.parse().ok()) {
                        if sub.v2 && state.topology.iter().any(|(i, _)| i == OutputId(id)) {
                            state.shortcut(
                                Action::Task(true, Some(OutputId(id))),
                                SERIAL_COUNTER.next_serial(),
                            )
                        }
                        continue;
                    }
                    if let Some(n) = cmd
                        .strip_prefix("1 workspace ")
                        .and_then(|s| s.parse().ok())
                    {
                        if state.valid_workspace(WorkspaceId(n)) {
                            state.shortcut(
                                Action::Switch(WorkspaceId(n)),
                                SERIAL_COUNTER.next_serial(),
                            );
                        }
                    } else if let Some(i) = cmd
                        .strip_prefix("1 launcher ")
                        .and_then(|s| s.parse::<u64>().ok())
                    {
                        state.panel_keyboard = None;
                        state.switch_direction = None;
                        if i == 0 {
                            state.launcher = None
                        } else if state.topology.get(OutputId(i)).is_ok() {
                            state.launcher = Some(OutputId(i));
                        }
                    }
                }
                Ok(PostAction::Continue)
            },
        )?;
        Ok(ctl)
    }
    pub fn update(&self, state: &mut AppState) {
        let mut sub = self.sub.borrow_mut();
        if sub.overview != state.launcher || state.switch_direction.is_some() {
            sub.overview = None;
        }
        let Some(peer) = sub.peer.as_ref() else {
            return;
        };
        let mut msg = format!(
            "{} state {} {}",
            if sub.v2 { 2 } else { 1 },
            state.active_workspace(),
            state.launcher.map_or(0, |i| i.0)
        );
        for (i, m) in state.topology.iter() {
            use std::fmt::Write;
            let b = m.bounds;
            let _ = write!(
                msg,
                " {}:{}:{}:{}:{}:{}:{}",
                i.0, m.name, b.x, b.y, b.width, b.height, m.scale
            );
        }
        if sub.v2 {
            use std::fmt::Write;
            for (n, name, empty) in state.space_rows() {
                let _ = write!(msg, "\nspace\t{n}\t{name}\t{}", u8::from(empty));
            }
            if state.peeking() {
                msg.push_str("\npeek-desktop");
            }
            if let Some(out) = state.panel_keyboard {
                let _ = write!(msg, "\npanel-focus\t{}", out.0);
            }
            for (out, _) in state.topology.iter().take(8) {
                let (count, title, app) = state.task_summary(out);
                let _ = write!(msg, "\n{}\t{}\t{}\t{}", out.0, count, title, app);
            }
        }
        if let Some(out) = state.launcher.filter(|_| sub.v2) {
            use std::fmt::Write;
            if let Some(next) = state.switch_direction {
                let _ = write!(msg, "\nswitch\t{}", if next { "next" } else { "previous" });
            }
            if sub.overview == Some(out) {
                msg.push_str("\noverview");
                for row in state.overview_rows() {
                    msg.push('\n');
                    msg.push_str(&row);
                }
            } else {
                for (id, title, app) in state.task_rows(out) {
                    let _ = write!(msg, "\ntask\t{id}\t{title}\t{app}");
                }
            }
        }
        if msg == sub.last {
            return;
        }
        match self.socket.send_to(msg.as_bytes(), peer) {
            Ok(_) => sub.last = msg,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
            Err(e) => {
                tracing::debug!(%e,"shell unsubscribed");
                state.panel_keyboard = None;
                state.visual_switcher = false;
                state.switch_direction = None;
                state.launcher = None;
                sub.peer = None;
            }
        }
    }
}
