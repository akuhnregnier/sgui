//! Shared canvas2D renderer: draw loop, pan/zoom, select, drag, hover, and the `window.__sgui` test hook.
use crate::ctx::{Ctx, Labels, Press, Sim, Style};
use leptos::html;
use leptos::prelude::*;
#[cfg(feature = "test-hooks")]
use serde_json::json;
use std::{cell::RefCell, f64::consts::PI, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

struct Palette {
    edge: &'static str,
    edge_hi: &'static str,
    text: &'static str,
    ring: &'static str,
    grid: &'static str,
}

const LIGHT: Palette = Palette {
    edge: "#b6bcc8",
    edge_hi: "#3b6fd4",
    text: "#1d2230",
    ring: "#000000",
    grid: "#e6e8ee",
};
const DARK: Palette = Palette {
    edge: "#4a5060",
    edge_hi: "#6b9bff",
    text: "#e6e8ee",
    ring: "#ffffff",
    grid: "#23262e",
};

fn append_polygon(c: &CanvasRenderingContext2d, x: f64, y: f64, r: f64, n: u32, rot: f64) {
    for k in 0..n {
        let a = rot + 2.0 * PI * k as f64 / n as f64;
        let (px, py) = (x + r * a.cos(), y + r * a.sin());
        if k == 0 {
            c.move_to(px, py);
        } else {
            c.line_to(px, py);
        }
    }
    c.close_path();
}

/// Append a mapping shape to the current path (no `begin_path`), so many shapes can be filled in one call.
fn append_shape(c: &CanvasRenderingContext2d, x: f64, y: f64, r: f64, shape: &str) {
    match shape {
        "square" => append_polygon(c, x, y, r * 1.3, 4, PI / 4.0),
        "diamond" => append_polygon(c, x, y, r * 1.3, 4, 0.0),
        "hexagon" => append_polygon(c, x, y, r * 1.1, 6, 0.0),
        _ => {
            c.move_to(x + r, y);
            let _ = c.arc(x, y, r, 0.0, 2.0 * PI);
        }
    }
}

/// Path of a mapping shape ("square" | "diamond" | "hexagon" | circle) at screen position `(x, y)`, radius `r`.
pub fn shape_path(c: &CanvasRenderingContext2d, x: f64, y: f64, r: f64, shape: &str) {
    c.begin_path();
    match shape {
        "square" | "diamond" | "hexagon" => append_shape(c, x, y, r, shape),
        _ => {
            let _ = c.arc(x, y, r, 0.0, 2.0 * PI);
        }
    }
}

fn round_rect(c: &CanvasRenderingContext2d, x: f64, y: f64, w: f64, h: f64, r: f64) {
    c.begin_path();
    c.move_to(x + r, y);
    let _ = c.arc_to(x + w, y, x + w, y + h, r);
    let _ = c.arc_to(x + w, y + h, x, y + h, r);
    let _ = c.arc_to(x, y + h, x, y, r);
    let _ = c.arc_to(x, y, x + w, y, r);
    c.close_path();
}

/// `hsl` colour ramp for a 0..=1 metric (pale to saturated blue).
fn metric_color(m: f64, dark: bool) -> String {
    let l = if dark { 30.0 + 40.0 * m } else { 82.0 - 42.0 * m };
    format!("hsl(215, 75%, {l:.0}%)")
}

/// Which part of the scene to draw: everything, the frozen rest (cached while dragging) or the live region.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Full,
    Static,
    Live,
}

impl Part {
    fn node(self, s: &Sim, i: usize) -> bool {
        match self {
            Part::Full => true,
            Part::Static => !s.layout.live().get(i).copied().unwrap_or(false),
            Part::Live => s.layout.live().get(i).copied().unwrap_or(false),
        }
    }
    fn edge(self, s: &Sim, e: &sgui_core::Edge) -> bool {
        let live = |i: usize| s.layout.live().get(i).copied().unwrap_or(false);
        match self {
            Part::Full => true,
            Part::Static => !(live(e.from) || live(e.to)),
            Part::Live => live(e.from) || live(e.to),
        }
    }
}

fn draw(s: &Sim, c: &CanvasRenderingContext2d, w: f64, h: f64, part: Part) {
    let pal = if s.dark { &DARK } else { &LIGHT };
    if part != Part::Live {
        c.clear_rect(0.0, 0.0, w, h);
        if s.style.grid {
            c.set_stroke_style_str(pal.grid);
            c.set_line_width(1.0);
            let step = 40.0 * s.view.k;
            c.begin_path();
            let (mut x, mut y) = (s.view.tx.rem_euclid(step), s.view.ty.rem_euclid(step));
            while x < w {
                c.move_to(x, 0.0);
                c.line_to(x, h);
                x += step;
            }
            while y < h {
                c.move_to(0.0, y);
                c.line_to(w, y);
                y += step;
            }
            c.stroke();
        }
        if let Some(f) = s.style.painter.backdrop {
            f(s, c, w, h);
        }
    }
    let focus = s.selected.or(s.hover);
    let g = &s.graph;
    let k = s.view.k;
    let edge_hi = |ei: usize, e: &sgui_core::Edge| {
        focus.is_some_and(|f| e.from == f || e.to == f) || s.hl_edges.get(ei).copied().unwrap_or(false)
    };
    let edge_on =
        |e: &sgui_core::Edge| e.from != e.to && (s.style.dim || (s.mask[e.from] && s.mask[e.to])) && part.edge(s, e);
    // Edges
    if let Some(f) = s.style.painter.edge {
        for (ei, e) in g.edges.iter().enumerate().filter(|(_, e)| edge_on(e)) {
            let faded = !(s.mask[e.from] && s.mask[e.to]);
            c.set_global_alpha(if faded { 0.08 } else { 1.0 });
            f(
                s,
                c,
                e,
                s.to_screen(s.layout.pos[e.from]),
                s.to_screen(s.layout.pos[e.to]),
                edge_hi(ei, e),
            );
        }
    } else {
        // Batched: one path + one stroke per (faded | normal | highlighted) group.
        let arrows = s.style.arrows && k >= 0.3;
        for group in 0..3u8 {
            let (col, lw, alpha) = match group {
                0 => (pal.edge, 1.0, 1.0),
                1 => (pal.edge_hi, 2.0, 1.0),
                _ => (pal.edge, 1.0, 0.08),
            };
            c.set_global_alpha(alpha);
            c.set_stroke_style_str(col);
            c.set_line_width(lw);
            c.begin_path();
            let mut any = false;
            for (ei, e) in g.edges.iter().enumerate().filter(|(_, e)| edge_on(e)) {
                let faded = !(s.mask[e.from] && s.mask[e.to]);
                let grp = if faded {
                    2
                } else if edge_hi(ei, e) {
                    1
                } else {
                    0
                };
                if grp != group {
                    continue;
                }
                let (ax, ay) = s.to_screen(s.layout.pos[e.from]);
                let (bx, by) = s.to_screen(s.layout.pos[e.to]);
                if (ax < -20.0 && bx < -20.0)
                    || (ay < -20.0 && by < -20.0)
                    || (ax > w + 20.0 && bx > w + 20.0)
                    || (ay > h + 20.0 && by > h + 20.0)
                {
                    continue;
                }
                any = true;
                c.move_to(ax, ay);
                if s.style.curved {
                    let (mx, my) = ((ax + bx) / 2.0 - (by - ay) * 0.15, (ay + by) / 2.0 + (bx - ax) * 0.15);
                    c.quadratic_curve_to(mx, my, bx, by);
                } else {
                    c.line_to(bx, by);
                }
            }
            if any {
                c.stroke();
            }
            if arrows && any && group != 2 {
                c.set_fill_style_str(col);
                c.begin_path();
                let mut cnt = 0;
                for (ei, e) in g.edges.iter().enumerate().filter(|(_, e)| edge_on(e)) {
                    if !(s.mask[e.from] && s.mask[e.to]) || (edge_hi(ei, e) as u8) != group {
                        continue;
                    }
                    let (ax, ay) = s.to_screen(s.layout.pos[e.from]);
                    let (bx, by) = s.to_screen(s.layout.pos[e.to]);
                    if ax.min(bx) > w || ax.max(bx) < 0.0 || ay.min(by) > h || ay.max(by) < 0.0 {
                        continue;
                    }
                    let rb = s.radius(e.to) * k;
                    let a = (by - ay).atan2(bx - ax);
                    let (tx, ty) = (bx - rb * a.cos(), by - rb * a.sin());
                    c.move_to(tx, ty);
                    c.line_to(tx - 7.0 * (a - 0.4).cos(), ty - 7.0 * (a - 0.4).sin());
                    c.line_to(tx - 7.0 * (a + 0.4).cos(), ty - 7.0 * (a + 0.4).sin());
                    c.close_path();
                    cnt += 1;
                    // One huge filled path is very slow to rasterise; fill in small chunks.
                    if cnt % 24 == 0 {
                        c.fill();
                        c.begin_path();
                    }
                }
                c.fill();
            }
        }
    }
    c.set_global_alpha(1.0);
    // Nodes
    c.set_font(s.style.painter.label_font.unwrap_or("11px system-ui, sans-serif"));
    c.set_text_align("center");
    let in_view = |x: f64, y: f64, r: f64| !(x < -r - 50.0 || y < -r - 50.0 || x > w + r + 50.0 || y > h + r + 50.0);
    let is_active =
        |i: usize| Some(i) == s.selected || Some(i) == s.hover || s.hl_nodes.get(i).copied().unwrap_or(false);
    let simple = s.style.painter.node.is_none() && !s.style.card && !s.style.color_by_metric;
    if simple {
        // Batched: one path + one fill per (type style, visible | dimmed).
        for (ti, st) in s.styles.iter().enumerate() {
            for vis in [true, false] {
                if !vis && !s.style.dim {
                    continue;
                }
                c.set_global_alpha(if vis { 1.0 } else { 0.12 });
                c.set_fill_style_str(&st.color);
                c.begin_path();
                let mut any = false;
                for i in 0..g.nodes.len() {
                    if s.node_style[i] as usize != ti || s.mask[i] != vis || !part.node(s, i) || is_active(i) {
                        continue;
                    }
                    let (x, y) = s.to_screen(s.layout.pos[i]);
                    let r = s.radius(i) * k;
                    if in_view(x, y, r) {
                        any = true;
                        append_shape(c, x, y, r, &st.shape);
                    }
                }
                if any {
                    c.fill();
                }
            }
        }
        c.set_global_alpha(1.0);
    }
    let labels_on = s.style.labels == Labels::Always && k > 0.5;
    for (i, n) in g.nodes.iter().enumerate() {
        if !(s.style.dim || s.mask[i]) || !part.node(s, i) {
            continue;
        }
        let active = is_active(i);
        let show = (labels_on && s.mask[i]) || Some(i) == s.selected || Some(i) == s.hover;
        if simple && !active && !show {
            continue;
        }
        let (x, y) = s.to_screen(s.layout.pos[i]);
        let r = s.radius(i) * k;
        if !in_view(x, y, r) {
            continue;
        }
        c.set_global_alpha(if s.mask[i] { 1.0 } else { 0.12 });
        if !simple || active {
            let st = &s.styles[s.node_style[i] as usize];
            match (s.style.color_by_metric, s.metric.get(i)) {
                (true, Some(&m)) => c.set_fill_style_str(&metric_color(m, s.dark)),
                _ => c.set_fill_style_str(&st.color),
            }
            let hl = s.hl_nodes.get(i).copied().unwrap_or(false);
            if let Some(f) = s.style.painter.node {
                f(s, c, i, x, y, r, active);
            } else {
                if s.style.card {
                    round_rect(c, x - r * 1.2, y - r * 0.8, r * 2.4, r * 1.6, r * 0.35);
                } else {
                    shape_path(c, x, y, r, &st.shape);
                }
                c.fill();
                if s.style.card {
                    c.set_stroke_style_str(pal.edge);
                    c.set_line_width(1.0);
                    c.stroke();
                }
                if active {
                    c.set_stroke_style_str(if hl && Some(i) != s.selected && Some(i) != s.hover {
                        pal.edge_hi
                    } else {
                        pal.ring
                    });
                    c.set_line_width(2.5);
                    c.stroke();
                }
            }
        }
        if show {
            c.set_fill_style_str(pal.text);
            let _ = c.fill_text(&n.label, x, y + r + 12.0);
        }
    }
    c.set_global_alpha(1.0);
}

fn now() -> f64 {
    web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
}

fn offscreen(w: u32, h: u32) -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let cv = web_sys::window()?
        .document()?
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;
    cv.set_width(w);
    cv.set_height(h);
    let c = cv
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    Some((cv, c))
}

/// Paint the scene. While a drag (or its cool-down) simulates only a local region, the frozen rest is drawn once
/// into an offscreen canvas and just blitted each frame, so per-frame cost scales with the live region only.
fn render(s: &mut Sim, c: &CanvasRenderingContext2d, canvas: &HtmlCanvasElement, dpr: f64, w: f64, h: f64) {
    let cached = !s.layout.live().is_empty() && !s.style.painter.animate;
    if !cached {
        s.cache_ok = false;
        let _ = c.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        draw(s, c, w, h, Part::Full);
        return;
    }
    let (pw, ph) = (canvas.width(), canvas.height());
    if s.cache
        .as_ref()
        .is_none_or(|(cv, _)| cv.width() != pw || cv.height() != ph)
    {
        s.cache = offscreen(pw, ph);
        s.cache_ok = false;
    }
    if s.cache_epoch != s.layout.live_epoch() {
        s.cache_epoch = s.layout.live_epoch();
        s.cache_ok = false;
    }
    let Some((cv, cc)) = s.cache.take() else { return };
    if !s.cache_ok {
        let _ = cc.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        draw(s, &cc, w, h, Part::Static);
        s.cache_ok = true;
    }
    let _ = c.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
    c.clear_rect(0.0, 0.0, pw as f64, ph as f64);
    let _ = c.draw_image_with_html_canvas_element(&cv, 0.0, 0.0);
    let _ = c.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
    draw(s, c, w, h, Part::Live);
    s.cache = Some((cv, cc));
}

fn frame(ctx: Ctx, canvas: &HtmlCanvasElement, c: &CanvasRenderingContext2d) {
    let dpr = web_sys::window().map(|w| w.device_pixel_ratio()).unwrap_or(1.0);
    let (w, h) = (canvas.client_width() as f64, canvas.client_height() as f64);
    let (pw, ph) = ((w * dpr) as u32, (h * dpr) as u32);
    let resized = canvas.width() != pw || canvas.height() != ph;
    if resized {
        canvas.set_width(pw);
        canvas.set_height(ph);
    }
    ctx.sim.update_value(|s| {
        if resized {
            s.dirty = true;
        }
        if s.needs_fit && w > 0.0 {
            s.needs_fit = false;
            s.auto_fit = true;
            s.fit(w, h);
        }
        if !s.layout.is_settled() {
            // Time-sliced simulation: as many iterations as fit the frame budget (a couple while dragging).
            let dragging = s.layout.dragged().is_some();
            let budget = if dragging {
                4.0
            } else {
                (13.0 - s.draw_ms).clamp(2.0, 10.0)
            };
            let max = if dragging { 3 } else { usize::MAX };
            let t0 = now();
            let mut it = 0;
            loop {
                s.layout.tick();
                it += 1;
                if s.layout.is_settled() || it >= max || now() - t0 >= budget {
                    break;
                }
            }
            if s.auto_fit && s.press.is_none() && s.layout.live().is_empty() && w > 0.0 {
                s.fit(w, h);
            }
            s.mark_moved();
        }
        s.dirty |= s.style.painter.animate;
        if s.dirty || s.dirty_live {
            if s.dirty {
                s.cache_ok = false;
            }
            let t0 = now();
            render(s, c, canvas, dpr, w, h);
            let ms = now() - t0;
            s.draw_ms = 0.8 * s.draw_ms + 0.2 * ms;
            s.dirty = false;
            s.dirty_live = false;
        }
    });
}

type RafCb = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

fn start_loop(ctx: Ctx, canvas: HtmlCanvasElement) {
    let Some(c) = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
    else {
        return;
    };
    let f: RafCb = Rc::new(RefCell::new(None));
    let g = f.clone();
    *g.borrow_mut() = Some(Closure::new(move || {
        if !canvas.is_connected() {
            f.borrow_mut().take();
            return;
        }
        frame(ctx, &canvas, &c);
        if let Some(w) = web_sys::window() {
            let _ = w.request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref());
        }
    }));
    if let Some(w) = web_sys::window() {
        let _ = w.request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref());
    }
}

/// Test hook: `window.__sgui.snapshot()` and `window.__sgui.settle()`. Only built with feature `test-hooks`.
#[cfg(feature = "test-hooks")]
pub fn install_debug_hook(ctx: Ctx) {
    let snapshot = Closure::<dyn Fn() -> JsValue>::new(move || {
        let v = ctx.sim.with_value(|s| {
            let rect = s.canvas.as_ref().map(|c| c.get_bounding_client_rect());
            let (ox, oy) = rect.map(|r| (r.left(), r.top())).unwrap_or((0.0, 0.0));
            let nodes: Vec<_> = s
                .graph
                .nodes
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    let p = s.layout.pos[i];
                    let (sx, sy) = s.to_screen(p);
                    json!({"id": n.id, "type": n.ty, "x": p[0], "y": p[1], "r": s.layout.radii[i],
                           "sx": sx + ox, "sy": sy + oy, "visible": s.mask[i]})
                })
                .collect();
            let edges: Vec<_> = s
                .graph
                .edges
                .iter()
                .map(|e| json!([s.graph.nodes[e.from].id, s.graph.nodes[e.to].id, e.ty]))
                .collect();
            json!({"ready": ctx.ready.get_untracked(), "nodes": nodes, "edges": edges,
                   "overlaps": s.layout.overlaps(), "settled": s.layout.is_settled(),
                   "selected": s.selected.map(|i| s.graph.nodes[i].id.clone()),
                   "visibleCount": s.mask.iter().filter(|&&b| b).count(), "k": s.view.k})
        });
        js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
    });
    let settle = Closure::<dyn Fn()>::new(move || {
        ctx.sim.update_value(|s| {
            s.layout.settle(300);
            s.dirty = true;
        })
    });
    let o = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&o, &"snapshot".into(), snapshot.as_ref());
    let _ = js_sys::Reflect::set(&o, &"settle".into(), settle.as_ref());
    snapshot.forget();
    settle.forget();
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &"__sgui".into(), &o);
    }
}

/// The shared canvas; variants only pick a `Style`.
#[component]
pub fn GraphCanvas(style: Style) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let node_ref = NodeRef::<html::Canvas>::new();
    Effect::new(move |_| {
        if let Some(canvas) = node_ref.get() {
            ctx.sim.update_value(|s| {
                s.style = style;
                s.refresh_metric();
                s.canvas = Some(canvas.clone());
                s.needs_fit = true;
                s.dirty = true;
            });
            start_loop(ctx, canvas);
        }
    });
    let pos = |ev: &web_sys::PointerEvent| (ev.offset_x() as f64, ev.offset_y() as f64);
    let down = move |ev: web_sys::PointerEvent| {
        let (x, y) = pos(&ev);
        if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
            let _ = t.set_pointer_capture(ev.pointer_id());
        }
        let hit = ctx.sim.with_value(|s| s.hit(x, y));
        ctx.sim.update_value(|s| {
            s.auto_fit = false;
            s.press = Some(Press {
                node: hit,
                last: (x, y),
                moved: false,
            });
            if let Some(i) = hit {
                s.layout.drag_start(i);
            }
        });
        if hit.is_some() {
            ctx.select(hit);
        }
    };
    let mv = move |ev: web_sys::PointerEvent| {
        let (x, y) = pos(&ev);
        ctx.sim.update_value(|s| match s.press.as_mut() {
            Some(p) => {
                let (dx, dy) = (x - p.last.0, y - p.last.1);
                p.last = (x, y);
                p.moved |= dx.abs() + dy.abs() > 0.0;
                match p.node {
                    Some(i) => {
                        let w = s.to_world(x, y);
                        s.layout.drag_to(i, w[0], w[1]);
                        s.mark_moved();
                    }
                    None => {
                        s.view.tx += dx;
                        s.view.ty += dy;
                        s.dirty = true;
                    }
                }
            }
            None => {
                let h = s.hit(x, y);
                if h != s.hover {
                    s.hover = h;
                    s.dirty = true;
                }
            }
        });
    };
    let up = move |_ev: web_sys::PointerEvent| {
        let clicked_bg = ctx.sim.try_update_value(|s| {
            s.layout.drag_end();
            let p = s.press.take();
            p.is_some_and(|p| p.node.is_none() && !p.moved)
        });
        if clicked_bg == Some(true) {
            ctx.select(None);
        }
    };
    let wheel = move |ev: web_sys::WheelEvent| {
        ev.prevent_default();
        let (x, y) = (ev.offset_x() as f64, ev.offset_y() as f64);
        let f = (-ev.delta_y() * 0.001).exp();
        ctx.sim.update_value(|s| {
            let k = (s.view.k * f).clamp(0.05, 8.0);
            let w = s.to_world(x, y);
            s.auto_fit = false;
            s.view.k = k;
            s.view.tx = x - w[0] * k;
            s.view.ty = y - w[1] * k;
            s.dirty = true;
        });
    };
    view! {
        <canvas data-testid="canvas" node_ref=node_ref on:pointerdown=down on:pointermove=mv
            on:pointerup=up on:pointercancel=up on:wheel=wheel></canvas>
    }
}
