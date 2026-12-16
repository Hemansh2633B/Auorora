//! Session-only output previews. Only an explicit compositor chord gives an editor a private fd.
use super::*;
use aurora_core::{native::Connector, output::Orientation};
use calloop::{
    generic::Generic, Interest, LoopHandle, Mode as PollMode, PostAction, RegistrationToken,
};
use std::{
    collections::BTreeMap,
    io,
    os::{fd::OwnedFd, unix::net::UnixDatagram},
    process::{Child, Command, Stdio},
    time::Duration,
};

#[derive(Clone)]
struct Target {
    name: String,
    enabled: bool,
    scale: u8,
    position: (i32, i32),
    rotation: Orientation,
    mode: Mode,
}
impl Target {
    fn parse(row: &str) -> Option<Self> {
        let fields: Vec<_> = row.split_ascii_whitespace().collect();
        let [name, on, timing, scale, x, y, rotation] = fields.as_slice() else {
            return None;
        };
        let (size, refresh) = timing.split_once('@')?;
        let (w, h) = size.split_once('x')?;
        Some(Self {
            name: (*name).into(),
            enabled: match *on {
                "0" => false,
                "1" => true,
                _ => return None,
            },
            scale: scale.parse().ok()?,
            position: (x.parse().ok()?, y.parse().ok()?),
            rotation: match *rotation {
                "Normal" => Orientation::Normal,
                "Left" => Orientation::Left,
                "Right" => Orientation::Right,
                "Inverted" => Orientation::Inverted,
                _ => return None,
            },
            mode: Mode {
                size: (w.parse::<i32>().ok()?, h.parse::<i32>().ok()?).into(),
                refresh: refresh.parse().ok()?,
            },
        })
    }
    fn policy(&self) -> Connector {
        Connector {
            name: self.name.clone(),
            enabled: self.enabled,
            mode: format!("{}x{}", self.mode.size.w, self.mode.size.h),
            refresh_mhz: Some(self.mode.refresh),
            x: Some(self.position.0),
            y: Some(self.position.1),
            scale: self.scale,
            transform: self.rotation,
        }
    }
}
struct Preview {
    targets: Vec<Target>,
    was_custom: bool,
    virtual_before: Option<Vec<aurora_core::output::HeadLayout>>,
    old_primary: String,
    primary: String,
    before: Vec<Connector>,
    prior_scanout: Vec<Connector>,
    scale: u8,
    secondary: Option<u8>,
    started: Instant,
    deadline: Instant,
    expected: Vec<String>,
    presented: bool,
}
struct Editor(Child, RegistrationToken, UnixDatagram);
impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[cfg(feature = "native")]
#[derive(Default)]
pub(crate) struct KmsStatus {
    pub owner: Option<String>,
    pub epoch: u64,
    pub published: u64,
    pub pending: usize,
    pub routes: BTreeMap<String, u32>,
    pub last_failure: Option<&'static str>,
}
#[derive(Default)]
pub(crate) struct Displays {
    pub modes: BTreeMap<String, Vec<Mode>>,
    #[cfg(feature = "native")]
    pub kms: KmsStatus,
    pub recreate: bool,
    pub atomic_ready: bool,
    pub restoring: Option<Vec<Connector>>,
    preview: Option<Preview>,
    editor: Option<Editor>,
    handle: Option<LoopHandle<'static, AppState>>,
    socket: String,
    listed: Option<String>,
    sequence: u64,
    generation: u64,
    pub custom_canvas: bool,
}
impl Displays {
    pub fn setup(&mut self, handle: LoopHandle<'static, AppState>, name: &str) {
        self.handle = Some(handle);
        self.socket = name.to_owned();
    }
    pub fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.listed = None;
    }
    #[cfg(feature = "native")]
    pub fn previewing(&self) -> bool {
        self.preview.is_some()
    }
    #[cfg(feature = "native")]
    pub fn generation(&self) -> u64 {
        self.generation
    }
    #[cfg(feature = "native")]
    pub fn atomic_proposal(&self) -> Option<Vec<Connector>> {
        self.restoring.clone().or_else(|| {
            self.preview
                .as_ref()
                .map(|p| p.targets.iter().map(Target::policy).collect())
        })
    }
    #[cfg(feature = "native")]
    pub fn changing_scanout(&self) -> bool {
        self.preview.is_some() || self.restoring.is_some()
    }
    pub fn wait(&self) -> Option<Duration> {
        self.preview
            .as_ref()
            .map(|v| v.deadline.saturating_duration_since(Instant::now()))
    }
}
impl AppState {
    pub(super) fn open_display_settings(&mut self) {
        if self.displays.editor.is_some() {
            return;
        }
        let Some(handle) = self.displays.handle.clone() else {
            return;
        };
        self.displays.invalidate();
        self.revert_display();
        let start = || -> io::Result<Editor> {
            let (socket, peer) = UnixDatagram::pair()?;
            socket.set_nonblocking(true)?;
            let events = socket.try_clone()?;
            let token = handle
                .insert_source(
                    Generic::new(socket, Interest::READ, PollMode::Level),
                    |_, sock, state| {
                        let mut buf = [0u8; 4097];
                        match sock.recv(&mut buf) {
                            Ok(n) if n > 0 && n < buf.len() => {
                                let reply = std::str::from_utf8(&buf[..n])
                                    .ok()
                                    .and_then(|cmd| state.display_command(cmd))
                                    .unwrap_or_else(|| "error".into());
                                let _ = sock.send(reply.as_bytes());
                            }
                            _ => (),
                        };
                        Ok::<_, io::Error>(PostAction::Continue)
                    },
                )
                .map_err(io::Error::other)?;
            let editor = if cfg!(debug_assertions) {
                std::env::current_exe()?.with_file_name("display-editor")
            } else {
                "/usr/libexec/aurora/display-editor".into()
            };
            match Command::new(editor)
                .env("WAYLAND_DISPLAY", &self.displays.socket)
                .env("GDK_BACKEND", "wayland")
                .env_remove("WAYLAND_SOCKET")
                .stdin(Stdio::from(OwnedFd::from(peer)))
                .spawn()
            {
                Ok(p) => {
                    use smithay::reexports::rustix::process::{pidfd_open, Pid, PidfdFlags};
                    let editor = Editor(p, token, events);
                    let watch = || -> io::Result<()> {
                        let fd = pidfd_open(Pid::from_child(&editor.0), PidfdFlags::empty())?;
                        handle
                            .insert_source(
                                Generic::new(fd, Interest::READ, PollMode::Level),
                                |_, _, state| {
                                    state.revert_display();
                                    if let Some(dead) = state.displays.editor.take() {
                                        if let Some(h) = &state.displays.handle {
                                            h.remove(dead.1);
                                        }
                                    }
                                    Ok::<_, io::Error>(PostAction::Remove)
                                },
                            )
                            .map_err(io::Error::other)?;
                        Ok(())
                    };
                    if let Err(e) = watch() {
                        handle.remove(token);
                        return Err(e);
                    }
                    Ok(editor)
                }
                Err(e) => {
                    handle.remove(token);
                    Err(e)
                }
            }
        };
        match start() {
            Ok(e) => self.displays.editor = Some(e),
            Err(e) => tracing::warn!(%e,"display editor unavailable"),
        }
    }
    fn inventory(&self) -> String {
        let mut text = if self.native { "drm" } else { "winit" }.to_owned();
        let mut rows = self.displays.modes.clone();
        for (id, m) in self.topology.iter() {
            rows.entry(m.name.clone())
                .or_insert_with(|| self.monitors[&id].output.modes());
        }
        for (name, modes) in rows.iter().take(8) {
            let active = self.topology.iter().find(|(_, m)| m.name == *name);
            let (on, mode, scale, x, y, rot) = if let Some((id, m)) = active {
                (
                    1,
                    self.monitors[&id].output.current_mode(),
                    m.scale,
                    m.bounds.x,
                    m.bounds.y,
                    m.orientation,
                )
            } else {
                (0, modes.first().copied(), 1, 0, 0, Orientation::Normal)
            };
            let Some(mode) = mode else { continue };
            text.push_str(&format!(
                "\n{name} {on} {}x{}@{} {scale} {x} {y} {rot:?}",
                mode.size.w, mode.size.h, mode.refresh
            ));
            for m in modes.iter().take(64) {
                text.push_str(&format!(" {}x{}@{}", m.size.w, m.size.h, m.refresh));
            }
        }
        text
    }
    fn display_command(&mut self, cmd: &str) -> Option<String> {
        self.check_display_timeout();
        if cmd == "list2" {
            let list = self.inventory();
            self.displays.listed = Some(list.clone());
            return Some(format!(
                "inventory {} {}\n{}",
                self.displays.generation,
                if self.config.outputs.primary_output.is_empty() {
                    "-"
                } else {
                    &self.config.outputs.primary_output
                },
                list
            ));
        }
        if cmd == "list" {
            let list = self.inventory();
            self.displays.listed = Some(list.clone());
            return Some(list);
        }
        if let Some((verb, seq)) = cmd.split_once(' ') {
            if verb == "keep" || verb == "revert" {
                let p = self.displays.preview.as_ref()?;
                if seq.parse::<u64>().ok()? != self.displays.sequence {
                    return None;
                }
                if verb == "revert" {
                    if !self.revert_display() {
                        return Some("rollback failed: ending session".into());
                    }
                    return Some(
                        if self.native {
                            "restoration requested"
                        } else {
                            "reverted"
                        }
                        .into(),
                    );
                }
                if p.presented && self.host_focused {
                    if self.native {
                        self.config.native.outputs = p.targets.iter().map(Target::policy).collect();
                        self.config.outputs.primary_output = p.primary.clone();
                    }
                    self.displays.preview = None;
                    return Some("kept".into());
                }
                return None;
            }
        }
        if self.displays.listed.as_ref() != Some(&self.inventory()) {
            return Some("stale".into());
        }
        if !self.host_focused
            || self.displays.preview.is_some()
            || self.displays.restoring.is_some()
        {
            return None;
        }
        let started = Instant::now();
        let sequence = self.displays.sequence.checked_add(1)?;
        if cmd.starts_with("batch ") {
            return self.batch(cmd, sequence, started);
        }
        if self.native {
            return Some("unsupported: send complete native layout".into());
        }
        // V1 scale previews cannot describe an already-custom virtual layout.
        if self.displays.custom_canvas {
            return Some("unsupported: use complete layout proposal".into());
        }
        let target = Target::parse(cmd.strip_prefix("try ")?)?;
        let name = target.name.as_str();
        let (enabled, scale, transform) = (target.enabled, target.scale, target.rotation);
        let (x, y) = target.position;
        let (w, h, r) = (target.mode.size.w, target.mode.size.h, target.mode.refresh);
        let active = self
            .topology
            .iter()
            .find(|(_, m)| m.name == name)
            .map(|(id, m)| (id, m.clone()));
        if !(1..=4).contains(&scale) {
            return None;
        }
        let mut expected = self
            .topology
            .iter()
            .map(|(_, m)| m.name.clone())
            .filter(|n| n.as_str() != name)
            .collect::<Vec<_>>();
        if enabled {
            expected.push(name.to_owned())
        }
        if expected.is_empty() {
            return None;
        }
        let preview = Preview {
            was_custom: self.displays.custom_canvas,
            virtual_before: None,
            old_primary: self.config.outputs.primary_output.clone(),
            primary: self.config.outputs.primary_output.clone(),
            targets: vec![target.clone()],
            prior_scanout: self.scanout_snapshot(),
            before: self.config.native.outputs.clone(),
            scale: self.config.outputs.scale,
            secondary: self.config.outputs.secondary_scale,
            started,
            deadline: started + Duration::from_secs(15),
            expected,
            presented: false,
        };
        let (id, m) = active?;
        let current = self.monitors[&id].output.current_mode()?;
        if !enabled
            || x != m.bounds.x
            || y != m.bounds.y
            || transform != m.orientation
            || current.size.w != w
            || current.size.h != h
            || current.refresh != r
        {
            return None;
        }
        if name == self.config.outputs.primary_name {
            if self.config.outputs.secondary_scale.is_none() {
                self.config.outputs.secondary_scale = Some(self.config.outputs.scale);
            }
            self.config.outputs.scale = scale;
        } else {
            self.config.outputs.secondary_scale = Some(scale);
        }
        self.resize_output(self.canvas);
        self.displays.preview = Some(preview);
        self.displays.listed = None;
        self.displays.sequence = sequence;
        Some(format!("preview {}", self.displays.sequence))
    }
    fn scanout_snapshot(&self) -> Vec<Connector> {
        if !self.native {
            return Vec::new();
        }
        self.topology
            .iter()
            .filter_map(|(id, m)| {
                let mode = self.monitors[&id].output.current_mode()?;
                Some(Connector {
                    name: m.name.clone(),
                    enabled: true,
                    mode: format!("{}x{}", mode.size.w, mode.size.h),
                    refresh_mhz: Some(mode.refresh),
                    x: Some(m.bounds.x),
                    y: Some(m.bounds.y),
                    scale: m.scale,
                    transform: m.orientation,
                })
            })
            .collect()
    }
    #[cfg(feature = "native")]
    pub(crate) fn scanout_published(&mut self) {
        if let Some(p) = self.displays.preview.as_ref() {
            self.config.outputs.primary_output = p.primary.clone();
        }
    }
    #[cfg(feature = "native")]
    pub(crate) fn lost_restoration_owner(&mut self) {
        if self.displays.restoring.take().is_some() {
            self.displays.kms.last_failure = Some("restoration-owner-lost");
            tracing::warn!("previous card unavailable; cannot restore its scanouts");
            if let Some(e) = self.displays.editor.as_ref() {
                let _ = e.2.send(b"rollback failed: prior card unavailable");
            }
        }
    }
    #[cfg(feature = "native")]
    pub(crate) fn restored_frame(&mut self) {
        if let Some(prior) = self.displays.restoring.take() {
            let lost = prior
                .iter()
                .filter(|h| !self.displays.modes.contains_key(&h.name))
                .count();
            if lost != 0 {
                self.displays.kms.last_failure = Some("restoration-output-lost");
                tracing::warn!(
                    lost,
                    "incomplete restoration: prior outputs physically unavailable"
                );
                if let Some(e) = self.displays.editor.as_ref() {
                    let _ = e.2.send(b"rollback failed: prior output unavailable");
                }
                return;
            }
            tracing::info!("surviving restored scanouts presented");
            if let Some(e) = self.displays.editor.as_ref() {
                let _ = e.2.send(b"reverted");
            }
        }
    }
    #[cfg(feature = "native")]
    pub(crate) fn check_restoration(&self) -> Result<(), String> {
        // Only validate after discovery has finished, not while heads are being built.
        if let Some(prior) = &self.displays.restoring {
            let current = self.scanout_snapshot();
            for old in prior {
                if self.displays.modes.contains_key(&old.name) && !current.contains(old) {
                    return Err(format!("could not restore prior scanout on {}: expected {} @ {:?} scale {} position {:?},{:?}, see connector diagnostics",old.name,old.mode,old.refresh_mhz,old.scale,old.x,old.y));
                }
            }
        }
        Ok(())
    }
    fn batch(&mut self, cmd: &str, sequence: u64, started: Instant) -> Option<String> {
        use aurora_core::display_plan::{plan, Timings};
        let mut lines = cmd.lines();
        let mut header = lines.next()?.split_whitespace();
        header.next()?;
        let generation = header.next()?.parse().ok()?;
        let primary = header.next()?;
        if header.next().is_some() {
            return None;
        }
        let mut heads = vec![];
        let mut targets = vec![];
        let mut inventory = Timings::new();
        for line in lines {
            if heads.len() == 8 {
                return None;
            }
            let target = Target::parse(line)?;
            heads.push(target.policy());
            targets.push(target);
        }
        if generation != self.displays.generation {
            return Some("stale".into());
        }
        for (name, modes) in &self.displays.modes {
            inventory.insert(
                name.clone(),
                modes
                    .iter()
                    .map(|m| (m.size.w, m.size.h, m.refresh))
                    .collect(),
            );
        }
        let proposal = match plan(
            generation,
            self.displays.generation,
            &inventory,
            &heads,
            primary,
        ) {
            Ok(p) => p,
            Err(e) => return Some(format!("invalid: {e}")),
        };
        if self.native && !self.displays.atomic_ready {
            return Some("unsupported: no acquired atomic card".into());
        }
        let mut layout = vec![];
        for t in targets.iter().filter(|t| t.enabled && !self.native) {
            let bounds = proposal.bounds[&t.name];
            if bounds.x + i32::try_from(bounds.width).ok()? > self.canvas.0
                || bounds.y + i32::try_from(bounds.height).ok()? > self.canvas.1
                || t.mode.size.w % i32::from(t.scale) != 0
                || t.mode.size.h % i32::from(t.scale) != 0
            {
                return Some(
                    "unsupported: virtual modes must fit the host canvas at an exact integer scale"
                        .into(),
                );
            }
            layout.push(aurora_core::output::HeadLayout {
                name: t.name.clone(),
                bounds,
                scale: t.scale,
                transform: t.rotation,
            });
        }
        let p = Preview {
            was_custom: self.displays.custom_canvas,
            virtual_before: (!self.native).then(|| {
                self.topology
                    .iter()
                    .map(|(_, m)| aurora_core::output::HeadLayout {
                        name: m.name.clone(),
                        bounds: m.bounds,
                        scale: m.scale,
                        transform: m.orientation,
                    })
                    .collect()
            }),
            old_primary: self.config.outputs.primary_output.clone(),
            primary: proposal.primary.clone(),
            prior_scanout: self.scanout_snapshot(),
            before: self.config.native.outputs.clone(),
            scale: self.config.outputs.scale,
            secondary: self.config.outputs.secondary_scale,
            expected: proposal.bounds.keys().cloned().collect(),
            targets,
            started,
            deadline: started + Duration::from_secs(15),
            presented: false,
        };
        if self.native {
            self.displays.recreate = true;
        } else {
            self.replace_virtual(&layout).ok()?;
            self.displays.custom_canvas = true;
            self.displays.invalidate();
            for h in heads {
                if h.name == self.config.outputs.primary_name {
                    self.config.outputs.scale = h.scale
                } else {
                    self.config.outputs.secondary_scale = Some(h.scale)
                }
            }
            self.config.outputs.primary_output = proposal.primary;
        }
        self.displays.preview = Some(p);
        self.displays.listed = None;
        self.displays.sequence = sequence;
        Some(format!("preview {}", self.displays.sequence))
    }
    pub(crate) fn display_presented(&mut self) {
        if let Some(p) = self.displays.preview.as_mut() {
            let target_ok = p.targets.iter().all(|t| {
                self.topology.iter().find(|(_, m)| m.name == t.name).map_or(
                    !t.enabled,
                    |(id, m)| {
                        t.enabled
                            && m.scale == t.scale
                            && m.orientation == t.rotation
                            && (m.bounds.x, m.bounds.y) == t.position
                            && ((!self.native && p.virtual_before.is_none())
                                || self.monitors.get(&id).and_then(|v| v.output.current_mode())
                                    == Some(t.mode))
                    },
                )
            });
            let previously_presented = p.presented;
            p.presented = target_ok
                && self.topology.iter().count() == p.expected.len()
                && p.expected
                    .iter()
                    .all(|name| self.topology.iter().any(|(_, m)| m.name == *name));
            if p.presented != previously_presented {
                let seq = self.displays.sequence;
                let event = if p.presented {
                    tracing::debug!(
                        sequence = seq,
                        preview_present_us = p.started.elapsed().as_micros(),
                        "preview targets presented"
                    );
                    "presented"
                } else {
                    "waiting"
                };
                if let Some(editor) = self.displays.editor.as_ref() {
                    let _ = editor.2.send(format!("{event} {seq}").as_bytes());
                }
            }
        }
    }
    pub(crate) fn check_display_timeout(&mut self) {
        if self.displays.wait() == Some(Duration::ZERO) {
            self.revert_display();
        }
    }
    pub(crate) fn revert_display(&mut self) -> bool {
        let Some(p) = self.displays.preview.take() else {
            return false;
        };
        self.config.outputs.primary_output = p.old_primary;
        self.displays.custom_canvas = p.was_custom;
        self.config.native.outputs = p.before;
        self.config.outputs.scale = p.scale;
        self.config.outputs.secondary_scale = p.secondary;
        if self.native {
            self.displays.restoring = Some(p.prior_scanout);
            self.displays.recreate = true;
        } else if let Some(before) = p.virtual_before {
            if let Err(e) = self.replace_virtual(&before) {
                tracing::error!(%e,"virtual restoration failed");
                self.running
                    .store(false, std::sync::atomic::Ordering::Relaxed);
                return false;
            }
            self.displays.invalidate();
        } else {
            self.resize_output(self.canvas);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::reexports::wayland_server::Display;

    #[test]
    fn two_head_preview_is_all_or_nothing() {
        let display = Display::<AppState>::new().unwrap();
        let mut config = Config::default();
        config.outputs.virtual_pair = true;
        let mut s = AppState::new(
            display.handle(),
            config,
            (800, 600),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        let list = s.display_command("list2").unwrap();
        let gen = list.split_whitespace().nth(1).unwrap();
        let batch=format!("batch {gen} aurora-1\naurora-0 1 400x600@60000 2 0 0 Normal\naurora-1 1 400x600@60000 4 400 0 Normal");
        let before = s.topology.iter().map(|(id, _)| id).collect::<Vec<_>>();
        assert_eq!(before.len(), 2);
        assert_ne!(
            s.display_command(&batch.replace("4 400", "0 400"))
                .as_deref(),
            Some("preview 1")
        );
        assert_eq!(s.config.outputs.scale, 1);
        assert!(s.displays.preview.is_none());
        assert_eq!(s.display_command(&batch).as_deref(), Some("preview 1"));
        assert_eq!(s.config.outputs.secondary_scale, Some(4));
        assert!(s.display_command("keep 1").is_none());
        s.display_presented();
        assert!(s.displays.preview.as_ref().unwrap().presented);
        assert!(s.display_command("keep 0").is_none());
        assert_eq!(s.display_command("revert 1").as_deref(), Some("reverted"));
        assert_eq!(s.config.outputs.scale, 1);
        assert_eq!(s.config.outputs.secondary_scale, None);
        assert!(s.config.outputs.primary_output.is_empty());
        assert_eq!(
            before,
            s.topology.iter().map(|(id, _)| id).collect::<Vec<_>>()
        );
        s.display_command("list2");
        assert_eq!(s.display_command(&batch).as_deref(), Some("stale"));
    }
    #[test]
    fn disable_restore_and_hotplug_allocate_new_instances() {
        let d = Display::<AppState>::new().unwrap();
        let mut cfg = Config::default();
        cfg.outputs.virtual_pair = true;
        let mut s = AppState::new(
            d.handle(),
            cfg,
            (800, 600),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        let first = s.topology.iter().map(|(id, _)| id).collect::<Vec<_>>();
        for n in 1..=8 {
            let inventory = s.display_command("list2").unwrap();
            let gen = inventory.split_whitespace().nth(1).unwrap();
            let batch=format!("batch {gen} aurora-0\naurora-0 1 400x600@60000 1 0 0 Normal\naurora-1 0 400x600@60000 1 400 0 Normal");
            assert_eq!(s.display_command(&batch), Some(format!("preview {n}")));
            assert_eq!(s.monitors.len(), 1);
            s.host_focus(false);
            assert!(s.displays.preview.is_none());
            assert_eq!(s.monitors.len(), 2);
            let ids = s.topology.iter().map(|(id, _)| id).collect::<Vec<_>>();
            assert_eq!(first[0], ids[0]);
            assert!(ids[1].0 >= first[1].0 + n);
            s.host_focus(true);
        }
    }
    #[test]
    fn broken_virtual_restore_never_acknowledges_success() {
        let display = Display::<AppState>::new().unwrap();
        let mut state = AppState::new(
            display.handle(),
            Config::default(),
            (800, 600),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        state.display_command("list2");
        let cmd = format!(
            "batch {} aurora-0\naurora-0 1 800x600@60000 1 0 0 Normal",
            state.displays.generation
        );
        assert_eq!(state.display_command(&cmd).as_deref(), Some("preview 1"));
        state
            .displays
            .preview
            .as_mut()
            .unwrap()
            .virtual_before
            .as_mut()
            .unwrap()[0]
            .scale = 0;
        assert_eq!(
            state.display_command("revert 1").as_deref(),
            Some("rollback failed: ending session")
        );
        assert!(!state.running.load(std::sync::atomic::Ordering::Relaxed));
    }
    #[cfg(feature = "native")]
    #[test]
    fn native_batch_fails_before_recreation_and_restoration_is_verified() {
        let d = Display::<AppState>::new().unwrap();
        let mut cfg = Config::default();
        cfg.outputs.virtual_pair = true;
        let mut s = AppState::new(
            d.handle(),
            cfg,
            (800, 600),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        s.native = true;
        let inventory = s.display_command("list2").unwrap();
        let gen = inventory.split_whitespace().nth(1).unwrap();
        let batch=format!("batch {gen} aurora-0\naurora-0 1 400x600@60000 1 0 0 Normal\naurora-1 1 400x600@60000 1 400 0 Normal");
        assert!(s
            .display_command(&batch)
            .unwrap()
            .starts_with("unsupported:"));
        assert!(!s.displays.recreate && s.displays.preview.is_none());
        s.displays.restoring = Some(s.scanout_snapshot());
        assert!(s.check_restoration().is_ok());
        let id = s.topology.iter().last().unwrap().0;
        s.withdraw(id);
        assert!(s.check_restoration().unwrap_err().contains("aurora-1"));
        s.displays.modes.remove("aurora-1");
        assert!(s.check_restoration().is_ok());
        s.restored_frame();
        assert!(s
            .session_info()
            .contains("last_failure=restoration-output-lost"));
        s.displays.restoring = Some(s.scanout_snapshot());
        s.lost_restoration_owner();
        assert!(s.displays.restoring.is_none());
        assert!(s
            .session_info()
            .contains("last_failure=restoration-owner-lost"));
    }
    #[cfg(feature = "native")]
    #[test]
    fn native_editor_stages_without_publishing_or_confirming_a_single_head() {
        let d = Display::<AppState>::new().unwrap();
        let mut cfg = Config::default();
        cfg.outputs.virtual_pair = true;
        let mut s = AppState::new(
            d.handle(),
            cfg,
            (800, 600),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        s.native = true;
        s.displays.atomic_ready = true;
        let baseline = s.scanout_snapshot();
        let list = s.display_command("list2").unwrap();
        let generation = list.split_whitespace().nth(1).unwrap();
        let before = s.config.native.outputs.clone();
        let request=format!("batch {generation} aurora-1\naurora-0 1 400x600@60000 1 400 0 Normal\naurora-1 1 400x600@60000 1 0 0 Normal");
        assert_eq!(s.display_command(&request).as_deref(), Some("preview 1"));
        assert_eq!(s.scanout_snapshot(), baseline);
        assert_eq!(s.config.native.outputs, before);
        assert!(s.display_command("keep 1").is_none());
        s.display_presented();
        assert!(s.display_command("keep 1").is_none());
        assert_eq!(
            s.display_command("revert 1").as_deref(),
            Some("restoration requested")
        );
        assert_eq!(s.displays.atomic_proposal(), Some(baseline));
    }
    #[test]
    fn preview_faults_without_a_device_or_clock_sleep() {
        let d = Display::<AppState>::new().unwrap();
        let mut s = AppState::new(
            d.handle(),
            Config::default(),
            (800, 600),
            Arc::new(AtomicBool::new(true)),
            None,
        )
        .unwrap();
        let try_two = "try aurora-0 1 800x600@60000 2 0 0 Normal";
        assert_eq!(s.display_command(try_two).as_deref(), Some("stale"));
        s.display_command("list").unwrap();
        for bad in [
            "try absent 1 800x600@60000 2 0 0 Normal",
            "try aurora-0 0 800x600@60000 1 0 0 Normal",
            "try aurora-0 1 800x600@60001 2 0 0 Normal",
            "try aurora-0 1 800x600@60000 5 0 0 Normal",
            "try aurora-0 1 800x600@60000 1 0 0 Sideways",
        ] {
            assert!(s.display_command(bad).is_none(), "{bad}");
        }
        assert_eq!(s.display_command(try_two).as_deref(), Some("preview 1"));
        assert!(s.display_command("keep 1").is_none());
        s.displays.preview.as_mut().unwrap().deadline = Instant::now();
        s.check_display_timeout();
        assert_eq!(s.config.outputs.scale, 1);
        s.display_command("list").unwrap();
        assert_eq!(s.display_command(try_two).as_deref(), Some("preview 2"));
        s.display_presented();
        assert!(s.display_command("keep 1").is_none());
        assert_eq!(s.display_command("keep 2").as_deref(), Some("kept"));
        assert_eq!(s.config.outputs.scale, 2);
        s.display_command("list").unwrap();
        s.resize_output((1024, 768));
        assert_eq!(s.display_command(try_two).as_deref(), Some("stale"));
    }
}
