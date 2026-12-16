//! Per-CRTC swapchain, damage history and page-flip completion payload.
use super::*;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::element::{
            memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
            utils::CropRenderElement,
            Id, Kind,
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
use std::io::Read;
render_elements! {pub(super) FrameElement<=GlesRenderer>;Window=CropRenderElement<WaylandSurfaceRenderElement<GlesRenderer>>,Pointer=WaylandSurfaceRenderElement<GlesRenderer>,Arrow=MemoryRenderBufferRenderElement<GlesRenderer>,}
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
pub(super) type Callbacks = Vec<(WlSurface, WlCallback)>;
pub(super) fn elements(
    id: OutputId,
    r: &mut GlesRenderer,
    s: &AppState,
    cursor: &Cursor,
) -> NativeResult<(Vec<FrameElement>, Vec<WlSurface>)> {
    let m = s.topology.get(id)?;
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
        if out != id {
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
    Ok((elements, roots))
}
pub(super) fn watermarks(
    roots: Vec<WlSurface>,
    states: &smithay::backend::renderer::element::RenderElementStates,
) -> Callbacks {
    let mut callbacks = Vec::new();
    for root in roots {
        with_surfaces_surface_tree(&root, |w, d| {
            if states.element_was_presented(Id::from(w)) {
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
    callbacks
}
pub(super) fn deliver(callbacks: Callbacks, elapsed: std::time::Duration) {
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
}
