//! Separate SCTK client; no compositor or renderer internals are linked here.
use aurora_shell_common::apps;
mod paint;
mod profile;
mod startup;
mod status;
use smithay_client_toolkit::reexports::protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;
mod wallpaper;
mod xstartup;
use aurora_core::{
    config::{Config, ShellConfig},
    panels::{Kind as WidgetKind, Panel, Style},
};
use smithay_client_toolkit::reexports::{
    calloop::{generic::Generic, EventLoop, Interest, LoopSignal, Mode, PostAction},
    calloop_wayland_source::WaylandSource,
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm, ShmHandler},
};
use std::{
    collections::HashMap,
    error::Error,
    fs,
    os::unix::net::UnixDatagram,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
    Connection, QueueHandle,
};

const SHORTCUTS: [(&str, &str); 4] = [
    ("Files", "org.aurora.Files.desktop"),
    ("Term", "org.aurora.Terminal.desktop"),
    ("Stats", "org.aurora.SystemMonitor.desktop"),
    ("Alerts", "aurora-notifications.desktop"),
];
const SHORTCUT_WIDTH: i32 = 58;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Background,
    Panel,
    Launcher,
}
struct Pane {
    panel: Option<Panel>,
    role: LayerSurface,
    out: wl_output::WlOutput,
    kind: Kind,
    size: (u32, u32),
    dirty: bool,
    hover: Option<i32>,
    pressed: bool,
}
struct Shell {
    activation: Option<XdgActivationV1>,
    keyboard_seat: Option<wl_seat::WlSeat>,
    pending: Option<startup::Pending>,
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    compositor: CompositorState,
    layers: LayerShell,
    panes: Vec<Pane>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    ctl: UnixDatagram,
    palette: [u32; 4],
    settings: ShellConfig,
    font: Option<ab_glyph::FontArc>,
    wallpaper: Option<gdk_pixbuf::Pixbuf>,
    artwork: aurora_shell_common::wallpaper::Loader,
    workspace: u8,
    peeking: bool,
    spaces: Vec<(u8, String)>,
    tasks: HashMap<u64, String>,
    running_tasks: Vec<(u64, String, String)>,
    task_picker: bool,
    outputs: HashMap<String, u64>,
    launcher: u64,
    error: Option<String>,
    query: String,
    selected: usize,
    apps: Vec<apps::App>,
    minute: u64,
    status: String,
    children: Vec<std::process::Child>,
}
struct SocketPath(PathBuf);
impl Drop for SocketPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let flag = args.next();
    if flag.as_deref() == Some(std::ffi::OsStr::new("--launch-id")) {
        use gdk_pixbuf::gio;
        let id = args
            .next()
            .and_then(|v| v.into_string().ok())
            .ok_or("missing desktop ID")?;
        let files = args
            .take(257)
            .map(gio::File::for_commandline_arg)
            .collect::<Vec<_>>();
        let sequence = aurora_shell_common::launch::registered(&id)
            .filter(|app| app.boolean("StartupNotify"))
            .and_then(|_| xstartup::Sequence::begin());
        let result = gdk_pixbuf::glib::MainContext::default().block_on(
            aurora_shell_common::launch::from_worker(
                &id,
                &files,
                sequence.as_ref().map(|s| s.id.as_str()),
            ),
        );
        if let Some(sequence) = sequence {
            sequence.finish();
        }
        result?;
        return Ok(());
    }
    if flag.as_deref() == Some(std::ffi::OsStr::new("--desktop-action")) {
        let id = args
            .next()
            .and_then(|v| v.into_string().ok())
            .ok_or("missing desktop ID")?;
        let key = args
            .next()
            .and_then(|v| v.into_string().ok())
            .ok_or("missing desktop action")?;
        if args.next().is_some() {
            return Err("unexpected desktop action argument".into());
        }
        gdk_pixbuf::glib::MainContext::default()
            .block_on(aurora_shell_common::launch::desktop_action(&id, &key, None))?;
        return Ok(());
    }
    let live = flag.is_none();
    let config = match flag {
        Some(flag) if flag == "--config" => {
            Config::read(&PathBuf::from(args.next().ok_or("missing config path")?))?
        }
        None => Config::load(None)?,
        _ => return Err("usage: aurora-shell [--config PATH]".into()),
    };
    if args.next().is_some() {
        return Err("unexpected shell argument".into());
    }
    let running = Arc::new(AtomicBool::new(true));
    let wake: Arc<Mutex<Option<LoopSignal>>> = Default::default();
    let r = running.clone();
    let w = wake.clone();
    ctrlc::set_handler(move || {
        r.store(false, Ordering::Relaxed);
        if let Some(s) = w.lock().unwrap().as_ref() {
            s.wakeup()
        }
    })?;
    while running.load(Ordering::Relaxed) {
        if let Err(e) = session(config.shell.clone(), live, &running, &wake) {
            eprintln!("aurora-shell: {e}");
        }
        *wake.lock().unwrap() = None;
        if running.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(600));
        }
    }
    Ok(())
}
fn session(
    settings: ShellConfig,
    live: bool,
    running: &AtomicBool,
    wake: &Mutex<Option<LoopSignal>>,
) -> Result<()> {
    let conn = Connection::connect_to_env()?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();
    let _status; // declared before the loop: drop sources before waiting on the helper
    let mut ev = EventLoop::<Shell>::try_new()?;
    _status = status::start(ev.handle());
    *wake.lock().unwrap() = Some(ev.get_signal());
    WaylandSource::new(conn.clone(), queue).insert(ev.handle())?;
    let name = std::env::var("WAYLAND_DISPLAY")?;
    if name.contains('/') {
        return Err("expected a nested Wayland socket basename".into());
    }
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("no runtime directory")?);
    let path = dir.join(format!("{name}.shell.{}", std::process::id()));
    let ctl = UnixDatagram::bind(&path)?;
    let _guard = SocketPath(path);
    ctl.connect(dir.join(format!("aurora-control-{name}")))?;
    ctl.set_nonblocking(true)?;
    ctl.send(b"1 hello")?;
    ctl.send(b"2 hello")?;
    ev.handle().insert_source(
        Generic::new(ctl.try_clone()?, Interest::READ, Mode::Level),
        |_, s, state| {
            let mut buf = [0u8; 16385];
            match s.recv(&mut buf) {
                Ok(n) if n == buf.len() => (),
                Ok(n) => {
                    if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                        state.receive(text)
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => (),
                Err(e) => return Err(e),
            }
            Ok(PostAction::Continue)
        },
    )?;
    let shm = Shm::bind(&globals, &qh)?;
    let apps = apps::discover_with_icons(&settings.favorites, &settings.icon_theme);
    let signal = ev.get_signal();
    let (artwork, images) = aurora_shell_common::wallpaper::Loader::start(move || signal.wakeup())?;
    artwork.select(&settings.wallpaper);
    let mut app = Shell {
        activation: globals.bind(&qh, 1..=1, ()).ok(),
        keyboard_seat: None,
        pending: None,
        pool: SlotPool::new(4096, &shm)?,
        shm,
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor: CompositorState::bind(&globals, &qh)?,
        layers: LayerShell::bind(&globals, &qh)?,
        panes: vec![],
        keyboard: None,
        pointer: None,
        ctl,
        palette: settings.chrome_palette(),
        font: paint::font(&settings.font_family),
        wallpaper: None,
        artwork,
        settings,
        workspace: 1,
        peeking: false,
        spaces: Vec::new(),
        tasks: HashMap::new(),
        running_tasks: Vec::new(),
        task_picker: false,
        outputs: HashMap::new(),
        launcher: 0,
        error: None,
        query: String::new(),
        selected: 0,
        apps,
        minute: 0,
        status: String::new(),
        children: vec![],
    };
    let profile = if live {
        profile::Watch::start(ev.get_signal())
    } else {
        None
    };
    let mut registry_generation = 0;
    let mut registry_source = None;
    while running.load(Ordering::Relaxed) {
        if let Some(cfg) = profile.as_ref().and_then(profile::Watch::take) {
            app.update_layout(cfg, &qh);
        }
        if let Ok((key, image)) = images.try_recv() {
            if key == app.settings.wallpaper {
                app.wallpaper = image.map(|i| i.pixbuf());
                app.invalidate(Kind::Background);
            }
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        if app.minute != now / 60 {
            app.minute = now / 60;
            app.invalidate(Kind::Panel);
        }
        app.sync_launcher(&qh);
        if let Some((generation, fd)) = apps::changes_since(registry_generation) {
            if let Some(token) = registry_source.take() {
                ev.handle().remove(token);
            }
            registry_generation = generation;
            if let Some(fd) = fd {
                registry_source = Some(ev.handle().insert_source(
                    Generic::new(fd, Interest::READ, Mode::Level),
                    |_, _, s| {
                        s.apps = apps::discover_with_icons(
                            &s.settings.favorites,
                            &s.settings.icon_theme,
                        );
                        s.selected = 0;
                        s.invalidate(Kind::Launcher);
                        s.invalidate(Kind::Panel);
                        Ok(PostAction::Continue)
                    },
                )?);
            }
        }
        app.render()?;
        conn.flush()?;
        let wait = app.launch_wait(Duration::from_secs(60 - now % 60));
        ev.dispatch(Some(wait), &mut app)?;
        if let Some(e) = conn.backend().last_error() {
            return Err(e.into());
        }
        app.children
            .retain_mut(|c| matches!(c.try_wait(), Ok(None)));
    }
    Ok(())
}
impl Shell {
    fn update_layout(&mut self, cfg: ShellConfig, qh: &QueueHandle<Self>) {
        if self.settings.wallpaper != cfg.wallpaper {
            self.settings.wallpaper.clone_from(&cfg.wallpaper);
            self.wallpaper = None;
            self.artwork.select(&cfg.wallpaper);
            self.invalidate(Kind::Background);
        }
        if self.settings.background != cfg.background
            || self.settings.accent != cfg.accent
            || self.settings.theme != cfg.theme
            || self.settings.font_family != cfg.font_family
        {
            if self.settings.font_family != cfg.font_family {
                self.font = paint::font(&cfg.font_family);
                self.settings.font_family.clone_from(&cfg.font_family);
            }
            self.settings.background = cfg.background;
            self.settings.accent = cfg.accent;
            self.settings.theme = cfg.theme;
            self.palette = cfg.chrome_palette();
            for kind in [Kind::Panel, Kind::Launcher, Kind::Background] {
                self.invalidate(kind);
            }
        }
        if self.settings.favorites != cfg.favorites || self.settings.icon_theme != cfg.icon_theme {
            self.settings.favorites.clone_from(&cfg.favorites);
            self.settings.icon_theme.clone_from(&cfg.icon_theme);
            self.apps = apps::discover_with_icons(&cfg.favorites, &cfg.icon_theme);
            self.selected = 0;
            self.invalidate(Kind::Launcher);
            self.invalidate(Kind::Panel);
        }
        let explicit_changed = self.settings.panels.is_some() != cfg.panels.is_some();
        if !explicit_changed && self.settings.panel_layout() == cfg.panel_layout() {
            return;
        }
        self.settings.panels = cfg.panels;
        self.settings.panel_edge = cfg.panel_edge;
        self.settings.panel_height = cfg.panel_height;
        for out in self.output_state.outputs().collect::<Vec<_>>() {
            let name = self
                .output_state
                .info(&out)
                .and_then(|i| i.name)
                .unwrap_or_default();
            let desired = self.settings.panels_for(&name);
            // Creation order is also exclusive-zone arrangement order. Preserve
            // the identical prefix; rebuild the rest, including reorders.
            let mut kept = 0;
            let mut changed = explicit_changed;
            self.panes.retain(|p| {
                if p.out != out || p.kind != Kind::Panel {
                    return true;
                }
                changed |= p.panel.as_ref() != desired.get(kept);
                if changed {
                    false
                } else {
                    kept += 1;
                    true
                }
            });
            for panel in desired.into_iter().skip(kept) {
                self.create(qh, out.clone(), Kind::Panel, Some(panel));
            }
        }
    }
    fn receive(&mut self, msg: &str) {
        let mut lines = msg.lines();
        let mut f = lines.next().unwrap_or("").split_whitespace();
        let mut tasks = HashMap::new();
        let mut running_tasks = Vec::new();
        let mut spaces = Vec::new();
        let mut peeking = false;
        for line in lines.take(64) {
            if line == "peek-desktop" {
                peeking = true;
                continue;
            }
            if let Some(row) = line.strip_prefix("space\t") {
                let mut f = row.splitn(3, '\t');
                if let (Some(id @ 1..=9), Some(name)) =
                    (f.next().and_then(|s| s.parse::<u8>().ok()), f.next())
                {
                    spaces.push((id, name.to_owned()));
                }
                continue;
            }
            if let Some(row) = line.strip_prefix("task\t") {
                let mut p = row.splitn(3, '\t');
                if let (Some(id), Some(title), Some(app)) =
                    (p.next().and_then(|s| s.parse().ok()), p.next(), p.next())
                {
                    running_tasks.push((id, title.into(), app.into()));
                }
                continue;
            }

            let mut p = line.splitn(4, '\t');
            if let (Some(out), Some(n), Some(title), Some(app)) = (
                p.next().and_then(|s| s.parse().ok()),
                p.next().and_then(|s| s.parse::<usize>().ok()),
                p.next(),
                p.next(),
            ) {
                if n > 0 {
                    tasks.insert(
                        out,
                        format!("{n} · {}", if title.is_empty() { app } else { title }),
                    );
                }
            }
        }
        if self.running_tasks != running_tasks {
            self.running_tasks = running_tasks;
            self.invalidate(Kind::Launcher)
        }
        if self.tasks != tasks {
            self.tasks = tasks;
            self.invalidate(Kind::Panel);
        }
        if !matches!(f.next(), Some("1" | "2")) || f.next() != Some("state") {
            return;
        }
        let Some(ws) = f.next().and_then(|v| v.parse::<u8>().ok()) else {
            return;
        };
        let Some(launcher) = f.next().and_then(|v| v.parse().ok()) else {
            return;
        };
        self.outputs.clear();
        for out in f.take(8) {
            let mut fields = out.split(':');
            if let (Some(id), Some(name)) =
                (fields.next().and_then(|v| v.parse().ok()), fields.next())
            {
                self.outputs.insert(name.into(), id);
            }
        }
        if self.spaces != spaces {
            self.spaces = spaces;
            self.invalidate(Kind::Panel);
        }
        if self.peeking != peeking {
            self.peeking = peeking;
            self.invalidate(Kind::Panel);
        }
        if self.workspace != ws {
            self.workspace = ws;
            self.invalidate(Kind::Panel);
        }
        self.launcher = launcher;
    }
    fn send(&self, cmd: String) {
        if let Err(e) = self.ctl.send(cmd.as_bytes()) {
            eprintln!("aurora-shell control: {e}")
        }
    }
    fn invalidate(&mut self, kind: Kind) {
        for p in &mut self.panes {
            p.dirty |= p.kind == kind;
        }
    }
    fn create(
        &mut self,
        qh: &QueueHandle<Self>,
        out: wl_output::WlOutput,
        kind: Kind,
        panel: Option<Panel>,
    ) {
        if self.panes.len() >= 80 {
            return;
        }
        let (l, anchor, size, key, zone) = match kind {
            Kind::Background => (
                Layer::Bottom,
                Anchor::all(),
                (0, 0),
                KeyboardInteractivity::None,
                -1,
            ),
            Kind::Panel => {
                let (a, size, zone) = panel
                    .as_ref()
                    .expect("panel role needs definition")
                    .geometry();
                (
                    Layer::Top,
                    Anchor::from_bits_truncate(a),
                    size,
                    KeyboardInteractivity::None,
                    zone,
                )
            }
            Kind::Launcher => (
                Layer::Overlay,
                Anchor::empty(),
                (500, 310),
                KeyboardInteractivity::Exclusive,
                0,
            ),
        };
        let role = self.layers.create_layer_surface(
            qh,
            self.compositor.create_surface(qh),
            l,
            Some("aurora-shell"),
            Some(&out),
        );
        role.set_anchor(anchor);
        if let Some(spec) = &panel {
            let [top, right, bottom, left] = spec.margins();
            role.set_margin(top, right, bottom, left);
        }
        role.set_size(size.0, size.1);
        role.set_exclusive_zone(zone);
        role.set_keyboard_interactivity(key);
        role.commit();
        self.panes.push(Pane {
            panel,
            role,
            out,
            kind,
            size: (0, 0),
            dirty: false,
            hover: None,
            pressed: false,
        });
    }
    fn id(&self, out: &wl_output::WlOutput) -> Option<u64> {
        self.outputs
            .get(&self.output_state.info(out)?.name?)
            .copied()
    }
    fn sync_launcher(&mut self, qh: &QueueHandle<Self>) {
        let target = self
            .output_state
            .outputs()
            .find(|out| self.id(out) == Some(self.launcher) && self.launcher != 0);
        self.panes
            .retain(|p| p.kind != Kind::Launcher || Some(&p.out) == target.as_ref());
        if let Some(out) = target {
            if !self.panes.iter().any(|p| p.kind == Kind::Launcher) {
                self.error = None;
                self.query.clear();
                if std::mem::take(&mut self.task_picker) {
                    self.query.push('@')
                }
                self.selected = 0;
                self.apps =
                    apps::discover_with_icons(&self.settings.favorites, &self.settings.icon_theme);
                self.create(qh, out, Kind::Launcher, None);
            }
        }
    }
    fn filtered(&self) -> Vec<usize> {
        let q = self.query.to_lowercase();
        if q.starts_with('=') {
            return Vec::new();
        }
        if let Some(query) = q.strip_prefix("actions:") {
            return aurora_core::bindings::DESKTOP_ACTIONS
                .iter()
                .enumerate()
                .filter(|(_, (id, title, _))| {
                    aurora_core::settings_catalog::matches(title, id, query)
                })
                .map(|(i, _)| i)
                .collect();
        }
        if let Some(query) = q.strip_prefix("settings:") {
            return aurora_core::settings_catalog::SECTIONS
                .iter()
                .enumerate()
                .filter(|(_, (name, hint))| {
                    aurora_core::settings_catalog::matches(name, hint, query)
                })
                .map(|(i, _)| i)
                .collect();
        }
        if let Some(q) = q.strip_prefix('@') {
            let q = q.trim();
            return self
                .running_tasks
                .iter()
                .enumerate()
                .filter(|(_, (_, t, a))| {
                    t.to_lowercase().contains(q) || a.to_lowercase().contains(q)
                })
                .map(|(i, _)| i)
                .collect();
        }
        self.apps
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                q.strip_prefix("category:").map_or_else(
                    || a.search.contains(&q),
                    |cat| {
                        a.categories
                            .iter()
                            .any(|v| v.eq_ignore_ascii_case(cat.trim()))
                    },
                )
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn render(&mut self) -> Result<()> {
        use paint::*;
        let [panel, fg, muted, hover] = self.palette;
        let results = if self.launcher != 0 {
            self.filtered()
        } else {
            vec![]
        };
        for pane in &mut self.panes {
            let (w, h) = pane.size;
            if !pane.dirty || w == 0 || h == 0 {
                continue;
            }
            let scale = self
                .output_state
                .info(&pane.out)
                .map_or(1, |i| i.scale_factor.clamp(1, 4));
            if w > 16384
                || h > 16384
                || u64::from(w) * u64::from(h) * (scale as u64).pow(2) > 16_777_216
                || self.pool.len() > 128 * 1024 * 1024
            {
                return Err("shell surface exceeds SHM budget".into());
            }
            let w = w as i32;
            let h = h as i32;
            let (buffer, buf) = self.pool.create_buffer(
                w * scale,
                h * scale,
                w * scale * 4,
                wl_shm::Format::Xrgb8888,
            )?;
            let mut c = Canvas {
                buf,
                scale,
                w: w * scale,
                h: h * scale,
                font: self.font.as_ref(),
            };
            let accent = self.settings.accent;
            match pane.kind {
                Kind::Background => {
                    if !self
                        .wallpaper
                        .as_ref()
                        .is_some_and(|p| wallpaper::draw(p, &mut c, self.settings.background))
                    {
                        c.fill(self.settings.background);
                    }
                }
                Kind::Panel if self.settings.panels.is_some() => {
                    let spec = pane.panel.as_ref().expect("panel");
                    let vertical = spec.vertical();
                    c.fill(if spec.style == Style::Accent {
                        accent
                    } else {
                        panel
                    });
                    let extent = if vertical { h } else { w };
                    let n = spec.widgets.len() as i32;
                    for (i, widget) in spec.widgets.iter().enumerate() {
                        let start = i as i32 * extent / n;
                        let end = (i as i32 + 1) * extent / n;
                        let (x, y, width) = if vertical {
                            (0, start, w)
                        } else {
                            (start, 0, end - start)
                        };
                        let caption = match widget.kind {
                            WidgetKind::PeekDesktop if self.peeking => "Restore windows".into(),
                            WidgetKind::Pager if widget.pager.numbers_only => {
                                format!("WS {}", self.workspace)
                            }
                            WidgetKind::Pager => self
                                .spaces
                                .iter()
                                .find(|(id, _)| *id == self.workspace)
                                .map_or_else(
                                    || format!("WS {}", self.workspace),
                                    |(_, name)| format!("WS {name}"),
                                ),
                            WidgetKind::Battery => {
                                aurora_shell_common::status::battery_label(&self.status).into()
                            }
                            WidgetKind::Clock => {
                                let hour = self.minute / 60 % 24;
                                if widget.hour12 {
                                    format!(
                                        "{}:{:02}{}",
                                        (hour + 11) % 12 + 1,
                                        self.minute % 60,
                                        if hour < 12 { "a" } else { "p" }
                                    )
                                } else {
                                    format!("{hour:02}:{:02}", self.minute % 60)
                                }
                            }
                            WidgetKind::Tasks => self
                                .output_state
                                .info(&pane.out)
                                .and_then(|i| i.name)
                                .and_then(|name| self.outputs.get(&name))
                                .and_then(|id| self.tasks.get(id))
                                .cloned()
                                .filter(|s| !s.is_empty())
                                .unwrap_or_else(|| "Tasks".into()),
                            WidgetKind::Volume => self
                                .status
                                .split(" · ")
                                .find(|s| s.starts_with("Vol ") || *s == "Muted")
                                .unwrap_or("Vol —")
                                .into(),
                            WidgetKind::Network => self
                                .status
                                .split(" · ")
                                .find(|s| matches!(*s, "Online" | "Connecting" | "Offline"))
                                .unwrap_or("Net —")
                                .into(),
                            WidgetKind::Tray => "Tray: GTK only".into(),
                            k => k.label().to_owned(),
                        };
                        c.text(
                            x + 2,
                            if vertical {
                                y + (end - start - 16) / 2
                            } else {
                                (h - 16) / 2
                            },
                            14.,
                            &caption
                                .chars()
                                .take((width / 11).max(1) as usize)
                                .collect::<String>(),
                            fg,
                        );
                    }
                }
                Kind::Panel => {
                    c.fill(panel);
                    let y = (h - 18) / 2;
                    if pane.hover == Some(0) {
                        c.tile(3, 3, BRAND - 7, h - 6, hover)
                    }
                    c.rect(8, y + 1, 18, 18, 0x10132a);
                    c.rect(10, y + 12, 3, 3, 0x36cde8);
                    c.rect(13, y + 9, 3, 3, 0x36cde8);
                    c.rect(16, y + 6, 3, 3, 0x887bff);
                    c.rect(19, y + 3, 3, 3, 0x887bff);
                    c.rect(22, y + 9, 3, 3, 0xffd982);
                    c.text(33, y, 18., "Aurora", fg);
                    for i in 1..=9 {
                        let x = BRAND + (i - 1) * STEP;
                        if pane.hover == Some(i) {
                            c.tile(
                                x,
                                3,
                                STEP - 2,
                                h - 6,
                                if pane.pressed { accent } else { hover },
                            );
                        }
                        if i == self.workspace as i32 {
                            c.rect(x, h - 3, STEP - 2, 3, accent);
                        }
                        c.text(
                            x + 8,
                            y,
                            17.,
                            &i.to_string(),
                            if pane.pressed && pane.hover == Some(i) {
                                panel
                            } else if i == self.workspace as i32 {
                                accent
                            } else {
                                muted
                            },
                        );
                    }
                    if w >= 1100 {
                        for (i, (label, entry)) in SHORTCUTS.iter().enumerate() {
                            let x = BRAND + 9 * STEP + i as i32 * SHORTCUT_WIDTH;
                            if let Some(app) = self.apps.iter().find(|a| a.matches_entry(entry)) {
                                if let Some(icon) = &app.icon {
                                    c.pixbuf(icon, x + 2, y + 1, 16);
                                } else {
                                    c.tile(x + 2, y + 2, 15, 15, accent);
                                }
                                c.text(x + 21, y, 13., label, fg);
                            }
                        }
                    }
                    if w >= 800 {
                        if let Some(title) = self
                            .output_state
                            .info(&pane.out)
                            .and_then(|v| v.name)
                            .and_then(|s| self.outputs.get(&s))
                            .and_then(|id| self.tasks.get(id))
                        {
                            let left = BRAND
                                + 9 * STEP
                                + 6
                                + if w >= 1100 { 4 * SHORTCUT_WIDTH } else { 0 };
                            let space = (w - 355 - left).max(0) / 13;
                            c.text(
                                left,
                                y,
                                15.,
                                &title.chars().take(space as usize).collect::<String>(),
                                fg,
                            );
                        }
                    }
                    if !self.status.is_empty() && w >= 540 {
                        let (left, text) = if w >= 800 {
                            (w - 355, self.status.as_str())
                        } else {
                            (w - 182, "Settings")
                        };
                        c.text(left, y, 15., text, muted);
                    }
                    if w > BRAND + 9 * STEP + 100 {
                        c.text(
                            w - 90,
                            y,
                            16.,
                            &format!("{:02}:{:02} UTC", (self.minute / 60) % 24, self.minute % 60),
                            fg,
                        );
                    }
                }
                Kind::Launcher => {
                    c.fill(panel);
                    c.rect(0, 0, w, 3, accent);
                    c.text(
                        18,
                        15,
                        20.,
                        self.error
                            .as_deref()
                            .unwrap_or(if self.query.starts_with('@') {
                                "Running windows"
                            } else {
                                "Apps · @ · settings: · actions: · =math"
                            }),
                        fg,
                    );
                    c.tile(16, 47, w - 32, 34, hover);
                    c.text(25, 53, 18., &format!("Search: {}", self.query), accent);
                    if let Some(expr) = self.query.strip_prefix('=') {
                        c.text(
                            24,
                            105,
                            16.,
                            &aurora_shell_common::calculator::answer(expr).unwrap_or_else(|| {
                                "Enter arithmetic or a compatible conversion".into()
                            }),
                            fg,
                        );
                    } else if results.is_empty() {
                        c.text(24, 105, 16., "No matches", muted);
                    }
                    let start = self.selected.saturating_sub(4);
                    for (row, &idx) in results.iter().skip(start).take(5).enumerate() {
                        let y = 92 + row as i32 * 40;
                        if start + row == self.selected {
                            c.tile(16, y, w - 32, 38, hover);
                            c.rect(16, y, 3, 38, accent);
                        }
                        if self.query.to_lowercase().starts_with("actions:") {
                            let (id, title, _) = aurora_core::bindings::DESKTOP_ACTIONS[idx];
                            c.text(26, y + 1, 17., title, fg);
                            c.text(26, y + 20, 13., id, muted);
                        } else if self.query.to_lowercase().starts_with("settings:") {
                            let (title, hint) = aurora_core::settings_catalog::SECTIONS[idx];
                            c.text(26, y + 1, 17., title, fg);
                            c.text(26, y + 20, 13., hint, muted);
                        } else if self.query.starts_with('@') {
                            let (id, title, app) = &self.running_tasks[idx];
                            let x = if let Some(icon) =
                                apps::identify(&self.apps, app).and_then(|a| a.icon.as_ref())
                            {
                                c.pixbuf(icon, 24, y + 4, 32);
                                68
                            } else {
                                26
                            };
                            c.text(
                                x,
                                y + 1,
                                17.,
                                if title.is_empty() { app } else { title },
                                fg,
                            );
                            c.text(
                                x,
                                y + 20,
                                13.,
                                &format!(
                                    "{app} · workspace {} · output {} · #{id}",
                                    self.workspace, self.launcher
                                ),
                                muted,
                            );
                        } else {
                            if let Some(icon) = &self.apps[idx].icon {
                                c.pixbuf(icon, 24, y + 4, 32);
                            } else {
                                c.tile(24, y + 4, 32, 32, accent);
                            }
                            c.text(68, y + 1, 17., &self.apps[idx].name, fg);
                            c.text(68, y + 20, 13., &self.apps[idx].description, muted);
                        }
                    }
                }
            }
            pane.role.wl_surface().set_buffer_scale(scale);
            pane.role
                .wl_surface()
                .damage_buffer(0, 0, w * scale, h * scale);
            buffer.attach_to(pane.role.wl_surface())?;
            pane.role.commit();
            if matches!(pane.kind, Kind::Background) {
                aurora_shell_common::autostart::session::shell_ready();
            }
            pane.dirty = false;
        }
        Ok(())
    }
}
impl CompositorHandler for Shell {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for Shell {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _conn: &Connection, qh: &QueueHandle<Self>, out: wl_output::WlOutput) {
        self.create(qh, out.clone(), Kind::Background, None);
        let name = self
            .output_state
            .info(&out)
            .and_then(|i| i.name)
            .unwrap_or_default();
        for spec in self.settings.panels_for(&name) {
            self.create(qh, out.clone(), Kind::Panel, Some(spec));
        }
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        for p in &mut self.panes {
            p.dirty |= p.out == output;
        }
    }

    fn output_destroyed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        out: wl_output::WlOutput,
    ) {
        self.panes.retain(|p| p.out != out);
    }
}

impl LayerShellHandler for Shell {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, role: &LayerSurface) {
        self.panes.retain(|p| &p.role != role);
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        role: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(p) = self.panes.iter_mut().find(|p| &p.role == role) {
            p.size = c.new_size;
            p.dirty = true;
        }
    }
}
impl SeatHandler for Shell {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            let keyboard = self
                .seat_state
                .get_keyboard(qh, &seat, None)
                .expect("Failed to create keyboard");
            self.keyboard_seat = Some(seat.clone());
            self.keyboard = Some(keyboard);
        }

        if capability == Capability::Pointer && self.pointer.is_none() {
            let pointer = self
                .seat_state
                .get_pointer(qh, &seat)
                .expect("Failed to create pointer");
            self.pointer = Some(pointer);
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_some() {
            self.keyboard_seat = None;
            self.pending.take();
            self.keyboard.take().unwrap().release();
        }

        if capability == Capability::Pointer && self.pointer.is_some() {
            self.pointer.take().unwrap().release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for Shell {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn press_key(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        serial: u32,
        e: KeyEvent,
    ) {
        if self.launcher == 0 {
            return;
        }
        self.error = None;
        match e.keysym {
            Keysym::Escape => {
                self.pending.take();
                self.send("1 launcher 0".into());
            }
            Keysym::Down => {
                self.selected = (self.selected + 1).min(self.filtered().len().saturating_sub(1))
            }
            Keysym::Up => self.selected = self.selected.saturating_sub(1),
            Keysym::Home => self.selected = 0,
            Keysym::End => self.selected = self.filtered().len().saturating_sub(1),
            Keysym::Page_Up => self.selected = self.selected.saturating_sub(5),
            Keysym::Page_Down => {
                self.selected = (self.selected + 5).min(self.filtered().len().saturating_sub(1))
            }
            Keysym::BackSpace => {
                self.query.pop();
                self.selected = 0;
            }
            Keysym::Return | Keysym::KP_Enter => {
                if self.query.to_lowercase().starts_with("actions:") {
                    if let Some(&idx) = self.filtered().get(self.selected) {
                        self.send(format!(
                            "2 action {} {}",
                            self.launcher,
                            aurora_core::bindings::DESKTOP_ACTIONS[idx].0
                        ));
                    }
                } else if self.query.to_lowercase().starts_with("settings:") {
                    if let Some(&idx) = self
                        .filtered()
                        .get(self.selected)
                        .filter(|_| self.children.len() < 64)
                    {
                        let name = aurora_core::settings_catalog::SECTIONS[idx].0;
                        match std::process::Command::new(status::settings_program())
                            .arg(name)
                            .spawn()
                        {
                            Ok(c) => {
                                self.children.push(c);
                                self.send("1 launcher 0".into())
                            }
                            Err(_) => self.error = Some("Cannot open Settings".into()),
                        }
                    }
                } else if self.query.starts_with('@') {
                    if let Some(&i) = self.filtered().get(self.selected) {
                        self.send(format!(
                            "2 focus {} {}",
                            self.launcher, self.running_tasks[i].0
                        ));
                    }
                } else if self.children.len() < 64 {
                    if let Some(&i) = self.filtered().get(self.selected) {
                        self.request_launch(i, serial, qh);
                    }
                }
            }
            _ => {
                if let Some(t) = e.utf8 {
                    if self.query.len() + t.len() <= 128 && !t.chars().any(char::is_control) {
                        self.query.push_str(&t);
                        self.selected = 0;
                    }
                }
            }
        }
        self.invalidate(Kind::Launcher);
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: u32,
    ) {
    }
}
impl PointerHandler for Shell {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for e in events {
            let Some(p) = self
                .panes
                .iter_mut()
                .find(|p| p.kind == Kind::Panel && p.role.wl_surface() == &e.surface)
            else {
                continue;
            };
            let x = e.position.0 as i32;
            let width = p.size.0 as i32;
            let quick = !self.status.is_empty()
                && width >= 540
                && x >= width - if width >= 800 { 355 } else { 182 }
                && x < width - 90;
            let start = paint::BRAND + 9 * paint::STEP;
            let target = if self.settings.panels.is_some() {
                let spec = p.panel.as_ref().expect("panel");
                let (pos, extent) = if spec.vertical() {
                    (e.position.1, p.size.1)
                } else {
                    (e.position.0, p.size.0)
                };
                let index =
                    ((pos.max(0.) as usize) * spec.widgets.len()) / (extent.max(1) as usize);
                if let PointerEventKind::Axis {
                    vertical,
                    horizontal,
                    ..
                } = &e.kind
                {
                    if let Some(widget) = spec
                        .widgets
                        .get(index)
                        .filter(|w| w.kind == WidgetKind::Pager)
                    {
                        let delta = if vertical.discrete != 0 {
                            vertical.discrete
                        } else {
                            horizontal.discrete
                        };
                        let ids: Vec<_> = self.spaces.iter().map(|r| r.0).collect();
                        if let Some(n) = widget.pager.scroll_target(&ids, self.workspace, delta) {
                            self.send(format!("1 workspace {n}"));
                        }
                        continue;
                    }
                }
                match spec.widgets.get(index).map(|w| w.kind) {
                    Some(WidgetKind::Launcher) => 0,
                    Some(WidgetKind::Tasks) => -2,
                    Some(WidgetKind::Notifications) => -6,
                    Some(WidgetKind::Desktop) => -7,
                    Some(WidgetKind::Volume) => -8,
                    Some(WidgetKind::Network) => -9,
                    Some(WidgetKind::Pager) => self
                        .spaces
                        .iter()
                        .find(|(n, _)| *n > self.workspace)
                        .or_else(|| self.spaces.first())
                        .map_or(10, |(n, _)| i32::from(*n)),
                    Some(WidgetKind::Files) => -3,
                    Some(WidgetKind::Terminal) => -4,
                    Some(WidgetKind::Monitor) => -5,
                    Some(WidgetKind::Trash) => -13,
                    Some(WidgetKind::Clipboard) => -10,
                    Some(WidgetKind::Battery) => -11,
                    Some(WidgetKind::MinimizeAll) => -12,
                    Some(WidgetKind::PeekDesktop) => -14,
                    _ => 10,
                }
            } else if width >= 1100 && (start..start + 4 * SHORTCUT_WIDTH).contains(&x) {
                -3 - (x - start) / SHORTCUT_WIDTH
            } else if width >= 800 && x >= paint::BRAND + 9 * paint::STEP && x < width - 355 {
                -2
            } else if quick {
                -1
            } else if x < paint::BRAND {
                0
            } else {
                1 + (x - paint::BRAND) / paint::STEP
            };
            let hover = (target <= 9 && !matches!(e.kind, PointerEventKind::Leave { .. }))
                .then_some(target);
            p.dirty |= p.hover != hover;
            p.hover = hover;
            match e.kind {
                PointerEventKind::Press { button: 0x110, .. } => {
                    p.pressed = true;
                    p.dirty = true;
                }
                PointerEventKind::Release { button: 0x110, .. } if p.pressed => {
                    p.pressed = false;
                    p.dirty = true;
                    let out = p.out.clone();
                    if hover == Some(-14) {
                        self.send("2 peek-desktop".into());
                    } else if hover == Some(-12) {
                        self.send("2 minimize-all".into());
                    } else if let Some(code @ (-6..=-3 | -10 | -13)) = hover {
                        let entry = if code == -13 {
                            "org.aurora.Files.desktop"
                        } else if code == -10 {
                            "aurora-clipboard.desktop"
                        } else {
                            SHORTCUTS[(-3 - code) as usize].1
                        };
                        if self.children.len() < 64 {
                            if let Some(app) = self.apps.iter().find(|a| a.matches_entry(entry)) {
                                match if code == -13 {
                                    app.open_trash()
                                } else {
                                    app.launch()
                                } {
                                    Ok(c) => self.children.push(c),
                                    Err(e) => eprintln!("Aurora panel: cannot launch {entry}: {e}"),
                                }
                            }
                        }
                    } else if hover == Some(-2) {
                        if let Some(i) = self.id(&out) {
                            self.task_picker = true;
                            self.send(format!("1 launcher {i}"));
                        }
                    } else if matches!(hover, Some(-1 | -7 | -8 | -9 | -11)) {
                        if self.children.len() < 64 {
                            let mut cmd = std::process::Command::new(status::settings_program());
                            if let Some(section) = match hover {
                                Some(-7) => Some("Panels"),
                                Some(-8) => Some("Audio"),
                                Some(-9) => Some("Network"),
                                Some(-11) => Some("Power"),
                                _ => None,
                            } {
                                cmd.arg(section);
                            }
                            if let Ok(child) = cmd.spawn() {
                                self.children.push(child);
                            }
                        }
                    } else if hover == Some(0) {
                        if let Some(i) = self.id(&out) {
                            self.send(format!("1 launcher {i}"));
                        }
                    } else if let Some(ws) = hover {
                        self.send(format!("1 workspace {ws}"));
                    }
                }
                _ => (),
            }
        }
    }
}
impl ShmHandler for Shell {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(Shell);
delegate_output!(Shell);
delegate_shm!(Shell);

delegate_seat!(Shell);
delegate_keyboard!(Shell);
delegate_pointer!(Shell);

delegate_layer!(Shell);

delegate_registry!(Shell);

impl ProvidesRegistryState for Shell {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}
