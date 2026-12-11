//! Per-CRTC swapchain, damage history and page-flip completion payload.
use super::*;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            damage::OutputDamageTracker,
            element::{
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
                utils::CropRenderElement,
                Id, Kind,
            },
            Bind,
        },
    },
    desktop::utils::with_surfaces_surface_tree,
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    reexports::wayland_server::{
        protocol::{wl_callback::WlCallback, wl_surface::WlSurface},
        Resource,
    },
    render_elements,
    utils::{Point, Rectangle, Transform},
    wayland::compositor::{with_states, SurfaceAttributes},
};
use std::{io::Read, time::Instant};
render_elements! {FrameElement<=GlesRenderer>;Window=CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,Pointer=WaylandSurfaceRenderElement<GlesRenderer>,Arrow=MemoryRenderBufferRenderElement<GlesRenderer>,}
pub(super) struct Cursor {
    image: MemoryRenderBuffer,
    hot: (i32, i32),
}
impl Cursor {
    pub fn load(i: &aurora_core::native::Input) -> Self {
        let theme = xcursor::CursorTheme::load(&i.cursor_theme);
        let img = theme.load_icon("left_ptr").and_then(|p| {
            let mut b = vec![];
            std::fs::File::open(p)
                .ok()?
                .take(4194305)
                .read_to_end(&mut b)
                .ok()?;
            if b.len() > 4194304 {
                return None;
            }
            xcursor::parser::parse_xcursor(&b)?
                .into_iter()
                .filter(|v| {
                    (1..=256).contains(&v.width)
                        && (1..=256).contains(&v.height)
                        && v.pixels_rgba.len() == (v.width * v.height * 4) as usize
                })
                .min_by_key(|v| i.cursor_size.abs_diff(v.size))
        });
        let (w, h, data, hot) = if let Some(v) = img {
            (
                v.width,
                v.height,
                v.pixels_rgba,
                (v.xhot as i32, v.yhot as i32),
            )
        } else {
            let w = i.cursor_size;
            let mut data = vec![0; (w * w * 4) as usize];
            for y in 0..w {
                for x in 0..=y / 2 {
                    let o = ((y * w + x) * 4) as usize;
                    let c = if x == 0 || x == y / 2 { 16 } else { 238 };
                    data[o..o + 4].copy_from_slice(&[c, c, c, 255]);
                }
            }
            (w, w, data, (0, 0))
        };
        Self {
            image: MemoryRenderBuffer::from_slice(
                &data,
                Fourcc::Abgr8888,
                (w as i32, h as i32),
                1,
                Transform::Normal,
                None,
            ),
            hot,
        }
    }
}
pub(super) struct Head {
    pub id: OutputId,
    pub name: String,
    pub mode: KMode,
    pub queue: GbmBufferedSurface<GbmAllocator<DrmDeviceFd>, Vec<(WlSurface, WlCallback)>>,
    pub damage: OutputDamageTracker,
    pub gate: FrameGate,
    pub last_flip: Option<Instant>,
    pub queued_at: Option<Instant>,
    pub last_kernel_stamp: Option<(u32, std::time::Duration)>,
}
impl Head {
    pub fn render(
        &mut self,
        r: &mut GlesRenderer,
        s: &AppState,
        cursor: &Cursor,
    ) -> NativeResult<()> {
        if !self.gate.start() {
            return Ok(());
        }
        let start = Instant::now();
        let m = s.topology.get(self.id)?;
        let b = m.bounds;
        let k = i32::from(m.scale);
        let mut elements = Vec::<FrameElement>::new();
        let mut roots = vec![];
        let pos = s.pointer.current_location();
        let local = pos - Point::from((f64::from(b.x), f64::from(b.y)));
        if b.contains(pos.x, pos.y) {
            match &s.cursor {
                CursorImageStatus::Named(_) => {
                    let p = (local - Point::from(cursor.hot).to_f64()).to_physical(k as f64);
                    elements.push(
                        MemoryRenderBufferRenderElement::from_buffer(
                            r,
                            p,
                            &cursor.image,
                            None,
                            None,
                            None,
                            Kind::Cursor,
                        )?
                        .into(),
                    );
                }
                CursorImageStatus::Surface(w) => {
                    let hot = with_states(w, |st| {
                        st.data_map
                            .get::<CursorImageSurfaceData>()
                            .and_then(|v| v.lock().ok())
                            .map(|v| v.hotspot)
                            .unwrap_or_default()
                    });
                    let p = (local - hot.to_f64()).to_physical_precise_round(k as f64);
                    elements.extend(
                        render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<_>>(
                            r,
                            w,
                            p,
                            k as f64,
                            1.,
                            Kind::Cursor,
                        )
                        .into_iter()
                        .map(FrameElement::Pointer),
                    );
                    roots.push(w.clone());
                }
                CursorImageStatus::Hidden => (),
            }
        }
        for (_, out, w, p, clip) in s.render_scene() {
            if out != self.id {
                continue;
            }
            let bounds = Rectangle::new(
                ((clip.x - b.x) * k, (clip.y - b.y) * k).into(),
                (clip.width as i32 * k, clip.height as i32 * k).into(),
            );
            elements.extend(
                render_elements_from_surface_tree::<_, WaylandSurfaceRenderElement<_>>(
                    r,
                    &w,
                    ((p.x - b.x) * k, (p.y - b.y) * k),
                    k as f64,
                    1.,
                    Kind::Unspecified,
                )
                .into_iter()
                .filter_map(|e| CropRenderElement::from_element(e, k as f64, bounds))
                .map(FrameElement::Window),
            );
            roots.push(w);
        }
        let (mut buf, age) = self.queue.next_buffer()?;
        let mut fb = r.bind(&mut buf)?;
        let result = self.damage.render_output(
            r,
            &mut fb,
            age as usize,
            &elements,
            [0.055, 0.067, 0.085, 1.],
        )?;
        // Keep a watermark, not a mutable view of callbacks: clients may commit
        // again between queue and vblank. A lost/revoked flip leaves callbacks
        // in the surface state so the rebuilt renderer can complete them.
        let mut callbacks = Vec::new();
        for root in roots {
            with_surfaces_surface_tree(&root, |w, d| {
                if result.states.element_was_presented(Id::from(w)) {
                    if let Some(last) = d
                        .cached_state
                        .get::<SurfaceAttributes>()
                        .current()
                        .frame_callbacks
                        .last()
                    {
                        callbacks.push((w.clone(), last.clone()));
                    }
                }
            });
        }
        if result.damage.is_some() || !callbacks.is_empty() {
            self.queue
                .queue_buffer(Some(result.sync), result.damage.cloned(), callbacks)?;
            self.gate.queued();
            self.queued_at = Some(Instant::now());
            tracing::debug!(output=%self.name,submit_us=start.elapsed().as_micros(),"queued KMS frame");
        }
        Ok(())
    }
    pub fn finish(
        &mut self,
        elapsed: std::time::Duration,
        meta: Option<DrmEventMetadata>,
    ) -> NativeResult<()> {
        if let Some(callbacks) = self.queue.frame_submitted()? {
            self.gate.complete();
            self.queued_at = None;
            for (w, last) in callbacks {
                if !w.is_alive() {
                    continue;
                }
                with_states(&w, |d| {
                    let mut attributes = d.cached_state.get::<SurfaceAttributes>();
                    let pending = &mut attributes.current().frame_callbacks;
                    if let Some(index) = pending.iter().position(|cb| cb == &last) {
                        for cb in pending.drain(..=index) {
                            cb.done(elapsed.as_millis() as u32);
                        }
                    }
                });
            }
            if let Some(DrmEventMetadata {
                sequence,
                time: DrmEventTime::Monotonic(stamp),
            }) = meta.filter(|v| matches!(v.time,DrmEventTime::Monotonic(t) if !t.is_zero()))
            {
                if let Some((prev, time)) = self.last_kernel_stamp.replace((sequence, stamp)) {
                    if let Some(dt) = stamp.checked_sub(time) {
                        tracing::debug!(output=%self.name,kernel_flip_interval_us=dt.as_micros(),sequence_delta=sequence.wrapping_sub(prev),"monotonic DRM timestamps");
                    }
                }
            }
            let now = Instant::now();
            if let Some(last) = self.last_flip.replace(now) {
                tracing::debug!(output=%self.name,interval_us=now.duration_since(last).as_micros(),"page flip dispatched");
            }
        }
        Ok(())
    }
}
