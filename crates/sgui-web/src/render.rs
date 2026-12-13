//! Shared canvas2D renderer: draw loop, pan/zoom, select, drag, hover, and the `window.__sgui` test hook.
use crate::{
    bundle,
    ctx::{Ctx, Press, Sim},
    look,
};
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
    outline: &'static str,
    accent: &'static str,
}

const LIGHT: Palette = Palette {
    edge: "#9aa2b2",
    edge_hi: "#3b6fd4",
    text: "#1d2230",
    ring: "#000000",
    outline: "rgba(20,24,33,0.55)",
    accent: "#3b6fd4",
};
const DARK: Palette = Palette {
    edge: "#5d6577",
    edge_hi: "#6b9bff",
    text: "#e6e8ee",
    ring: "#ffffff",
    outline: "rgba(240,242,248,0.6)",
    accent: "#6b9bff",
};

/// Append a look shape (see `look::unit`) to the current path (no `begin_path`), so many shapes fill in one call.
fn append_shape(c: &CanvasRenderingContext2d, x: f64, y: f64, r: f64, shape: &str) {
    match look::unit(shape) {
        [] => {
            c.move_to(x + r, y);
            let _ = c.arc(x, y, r, 0.0, 2.0 * PI);
        }
        pts => {
            for (k, (px, py)) in pts.iter().enumerate() {
                let (qx, qy) = (x + r * px, y + r * py);
                if k == 0 {
                    c.move_to(qx, qy);
                } else {
                    c.line_to(qx, qy);
                }
            }
            c.close_path();
        }
    }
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

/// Smooth route through bundle control points (Catmull-Rom spline as cubic Beziers; the end tangents follow
/// the last legs, which the arrowheads use too).
fn bundled_path(c: &CanvasRenderingContext2d, s: &Sim, pts: &[[f32; 2]]) {
    let sp = |p: [f32; 2]| s.to_screen([p[0] as f64, p[1] as f64]);
    let (x, y) = sp(pts[0]);
    c.move_to(x, y);
    let m = pts.len();
    for i in 0..m - 1 {
        let (c1, c2) = bundle::cr_controls(pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(m - 1)]);
        let ((x1, y1), (x2, y2), (x3, y3)) = (sp(c1), sp(c2), sp(pts[i + 1]));
        c.bezier_curve_to(x1, y1, x2, y2, x3, y3);
    }
}

/// Occupied label rectangles bucketed into 64 x 16 px cells (screen space), for overlap tests.
#[derive(Default)]
struct LabelGrid {
    cells: std::collections::HashMap<(i32, i32), Vec<[f64; 4]>>,
}

impl LabelGrid {
    fn range(x: f64, y: f64, w: f64, h: f64) -> (i32, i32, i32, i32) {
        (
            (x / 64.0).floor() as i32,
            (y / 16.0).floor() as i32,
            ((x + w) / 64.0).floor() as i32,
            ((y + h) / 16.0).floor() as i32,
        )
    }
    /// Reserve the rectangle unless it overlaps a placed one; returns whether it was free.
    fn place(&mut self, x: f64, y: f64, w: f64, h: f64) -> bool {
        let (cx0, cy0, cx1, cy1) = Self::range(x, y, w, h);
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                let hit = self.cells.get(&(cx, cy)).is_some_and(|v| {
                    v.iter()
                        .any(|r| x < r[0] + r[2] && x + w > r[0] && y < r[1] + r[3] && y + h > r[1])
                });
                if hit {
                    return false;
                }
            }
        }
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                self.cells.entry((cx, cy)).or_default().push([x, y, w, h]);
            }
        }
        true
    }
}

fn draw(s: &Sim, c: &CanvasRenderingContext2d, w: f64, h: f64, part: Part) {
    let pal = if s.dark { &DARK } else { &LIGHT };
    if part != Part::Live {
        c.clear_rect(0.0, 0.0, w, h);
        if s.radial.fx.active {
            // Focus rings.
            let (cx, cy) = s.to_screen(s.layout.pos[s.radial.fx.centre]);
            c.set_stroke_style_str(pal.accent);
            c.set_fill_style_str(pal.accent);
            c.set_global_alpha(0.4);
            c.set_line_width(1.2);
            c.set_font("10px system-ui, sans-serif");
            c.set_text_align("center");
            let _ = c.set_line_dash(&dash(true));
            for (d, r) in &s.radial.rings {
                let rr = r * s.view.k;
                c.begin_path();
                let _ = c.arc(cx, cy, rr, 0.0, 2.0 * PI);
                c.stroke();
                let _ = c.fill_text(&format!("DEPTH {d}"), cx, cy - rr - 4.0);
            }
            let _ = c.set_line_dash(&dash(false));
            c.set_global_alpha(1.0);
        }
        if s.hier.fx.active {
            // Row guides: one dashed line per hop level, labelled at the left edge.
            c.set_stroke_style_str(pal.accent);
            c.set_fill_style_str(pal.accent);
            c.set_global_alpha(0.4);
            c.set_line_width(1.2);
            c.set_font("10px system-ui, sans-serif");
            c.set_text_align("left");
            let _ = c.set_line_dash(&dash(true));
            for (level, y) in &s.hier.rows {
                let sy = s.to_screen([0.0, *y]).1;
                c.begin_path();
                c.move_to(0.0, sy);
                c.line_to(w, sy);
                c.stroke();
                let name = match level.cmp(&0) {
                    std::cmp::Ordering::Less => format!("UP {}", -level),
                    std::cmp::Ordering::Equal => "SELECTED".to_owned(),
                    std::cmp::Ordering::Greater => format!("DOWN {level}"),
                };
                let _ = c.fill_text(&name, 6.0, sy - 4.0);
            }
            let _ = c.set_line_dash(&dash(false));
            c.set_global_alpha(1.0);
        }
    }
    let focus = s.selected.or(s.hover);
    let g = &s.graph;
    let k = s.view.k;
    let edge_hi = |ei: usize, e: &sgui_core::Edge| {
        focus.is_some_and(|f| e.from == f || e.to == f) || s.hl_edges.get(ei).copied().unwrap_or(false)
    };
    let edge_on = |e: &sgui_core::Edge| e.from != e.to && s.mask[e.from] && s.mask[e.to] && part.edge(s, e);
    let bundle = s.bundle.as_ref().filter(|_| s.bundle_on);
    // Edges: one path + one stroke per (normal | highlighted) group; highlighted ones are always straight.
    let arrows = k >= 0.3 && s.layout.params.arrow_size > 0.0;
    let asz = s.layout.params.arrow_size;
    for group in 0..2u8 {
        let (col, lw, alpha) = if group == 0 {
            (
                pal.edge,
                1.0,
                if bundle.is_none() {
                    1.0
                } else if g.edges.len() > 2000 {
                    0.4
                } else {
                    0.7
                },
            )
        } else {
            (pal.edge_hi, 2.0, 1.0)
        };
        c.set_global_alpha(alpha);
        c.set_stroke_style_str(col);
        c.set_line_width(lw);
        c.begin_path();
        let mut any = false;
        for (ei, e) in g.edges.iter().enumerate().filter(|(_, e)| edge_on(e)) {
            if edge_hi(ei, e) as u8 != group {
                continue;
            }
            let bp = bundle.filter(|_| group == 0).map(|b| (b.path(ei), b.bbox[ei]));
            if let Some((pts, bb)) = bp.filter(|(p, _)| p.len() >= 2) {
                let (x0, y0) = s.to_screen([bb[0] as f64, bb[1] as f64]);
                let (x1, y1) = s.to_screen([bb[2] as f64, bb[3] as f64]);
                if x1 < -20.0 || y1 < -20.0 || x0 > w + 20.0 || y0 > h + 20.0 {
                    continue;
                }
                any = true;
                bundled_path(c, s, pts);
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
            c.line_to(bx, by);
        }
        if any {
            c.stroke();
        }
        // Arrowheads on bundled normal edges only for small graphs (they clutter bundles).
        let arrows_here = arrows && (group == 1 || bundle.is_none() || g.edges.len() <= 1500);
        if arrows_here && any {
            c.set_fill_style_str(col);
            c.begin_path();
            let mut cnt = 0;
            for (ei, e) in g.edges.iter().enumerate().filter(|(_, e)| edge_on(e)) {
                if edge_hi(ei, e) as u8 != group {
                    continue;
                }
                let (bx, by) = s.to_screen(s.layout.pos[e.to]);
                let from = match bundle.filter(|_| group == 0).map(|b| b.path(ei)) {
                    Some(p) if p.len() >= 2 => s.to_screen([p[p.len() - 2][0] as f64, p[p.len() - 2][1] as f64]),
                    _ => s.to_screen(s.layout.pos[e.from]),
                };
                let (ax, ay) = from;
                if ax.min(bx) > w || ax.max(bx) < 0.0 || ay.min(by) > h || ay.max(by) < 0.0 {
                    continue;
                }
                let rb = s.radius(e.to) * k;
                let a = (by - ay).atan2(bx - ax);
                let (tx, ty) = (bx - rb * a.cos(), by - rb * a.sin());
                c.move_to(tx, ty);
                c.line_to(tx - asz * (a - 0.4).cos(), ty - asz * (a - 0.4).sin());
                c.line_to(tx - asz * (a + 0.4).cos(), ty - asz * (a + 0.4).sin());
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
    c.set_global_alpha(1.0);
    // Nodes: batched per look (one path, one fill, one outline); active ones are drawn individually after.
    c.set_font("11px system-ui, sans-serif");
    c.set_text_align("center");
    let in_view = |x: f64, y: f64, r: f64| !(x < -r - 50.0 || y < -r - 50.0 || x > w + r + 50.0 || y > h + r + 50.0);
    let is_active =
        |i: usize| Some(i) == s.selected || Some(i) == s.hover || s.hl_nodes.get(i).copied().unwrap_or(false);
    c.set_line_width(1.0);
    c.set_stroke_style_str(pal.outline);
    for (ti, lk) in s.looks.iter().enumerate() {
        c.set_fill_style_str(lk.color(s.dark));
        c.begin_path();
        let mut any = false;
        for i in 0..g.nodes.len() {
            if s.node_style[i] as usize != ti || !s.mask[i] || !part.node(s, i) || is_active(i) {
                continue;
            }
            let (x, y) = s.to_screen(s.layout.pos[i]);
            let r = s.radius(i) * k;
            if in_view(x, y, r) {
                any = true;
                append_shape(c, x, y, r, lk.shape);
            }
        }
        if any {
            c.fill();
            c.stroke();
        }
    }
    let labels_on = k > 0.5;
    // Active (selected / hovered / highlighted) nodes first; their labels are always shown.
    let mut cand: Vec<(u8, usize, f64, f64, f64)> = Vec::new();
    for i in 0..g.nodes.len() {
        if !s.mask[i] {
            continue;
        }
        let prio = if Some(i) == s.selected || Some(i) == s.hover {
            2
        } else if is_active(i) {
            1
        } else {
            0
        };
        if !labels_on && prio == 0 {
            continue;
        }
        let (x, y) = s.to_screen(s.layout.pos[i]);
        let r = s.radius(i) * k;
        if in_view(x, y, r) {
            cand.push((prio, i, x, y, r));
        }
    }
    // Labels placed greedily by priority (selection/hover, highlight, degree) into a coarse spatial grid: a label
    // that would overlap an already placed one is skipped. Cost O(m log m + m) per frame, no pairwise scan.
    cand.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(s.adj[b.1].len().cmp(&s.adj[a.1].len()))
            .then(a.1.cmp(&b.1))
    });
    let mut grid = LabelGrid::default();
    for &(prio, i, x, y, r) in &cand {
        let active = is_active(i);
        let n = &g.nodes[i];
        let (lw, ly) = (crate::ctx::label_width(&n.label), y + r + 12.0);
        let free = grid.place(x - lw / 2.0, ly - 10.0, lw, 13.0);
        let show = prio == 2 || (labels_on && free);
        if !part.node(s, i) {
            continue;
        }
        if active {
            let lk = &s.looks[s.node_style[i] as usize];
            let hl = s.hl_nodes.get(i).copied().unwrap_or(false);
            c.begin_path();
            append_shape(c, x, y, r * 1.1, lk.shape);
            c.set_fill_style_str(lk.color(s.dark));
            c.fill();
            c.set_stroke_style_str(if hl && Some(i) != s.selected && Some(i) != s.hover {
                pal.edge_hi
            } else {
                pal.ring
            });
            c.set_line_width(2.5);
            c.stroke();
            c.set_stroke_style_str(pal.outline);
            c.set_line_width(1.0);
        }
        if show {
            c.set_fill_style_str(pal.text);
            let _ = c.fill_text(&n.label, x, ly);
        }
    }
    c.set_global_alpha(1.0);
}

fn dash(on: bool) -> wasm_bindgen::JsValue {
    let a = js_sys::Array::new();
    if on {
        a.push(&4.0.into());
        a.push(&6.0.into());
    }
    a.into()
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
    let cached = !s.layout.live().is_empty();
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
        let (ow, oh) = s.canvas_size;
        s.canvas_size = (w, h);
        if (ow, oh) != (w, h) && ow > 0.0 && w > 0.0 && !s.needs_fit {
            if !s.user_view {
                s.fit_pending = true; // splitter / window resize: refit to the new free area
            } else {
                // The user placed the view: keep the graph centred where it was, no jump.
                s.view.tx += (w - ow) / 2.0;
                s.view.ty += (h - oh) / 2.0;
                s.dirty = true;
            }
        }
        if s.fit_pending && s.press.is_none() {
            s.fit_pending = false;
            s.needs_fit = true;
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
        let calm =
            s.layout.is_settled() && s.layout.live().is_empty() && s.press.as_ref().is_none_or(|p| p.node.is_none());
        if !calm {
            s.bundle_job = None;
        }
        if s.bundle_on && s.bundle.is_none() && calm && !s.graph.edges.is_empty() {
            // Settled: route all edges in time slices (cached until the layout or visible set changes).
            if s.bundle_job.is_none() {
                s.bundle_job = Some(bundle::Bundler::new(&s.layout.pos, &s.mask, &s.graph.edges, 0.85));
            }
            let t0 = now();
            let mut done = false;
            if let Some(j) = s.bundle_job.as_mut() {
                while !done && now() - t0 < 6.0 {
                    done = j.step(64);
                }
            }
            if done {
                s.bundle = s.bundle_job.take().map(|j| j.finish());
                s.dirty = true;
                s.cache_ok = false;
            }
        }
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
    // The hover card anchor follows the node every frame (pan, zoom, settling, mode switch, filtering).
    if let Some(h) = ctx.hover.get_untracked() {
        ctx.set_hover(Some(h.node));
    }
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

/// Test hook: `window.__sgui.snapshot()`, `.state()` (light) and `.settle()`. Only built with feature `test-hooks`.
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
                           "sx": sx + ox, "sy": sy + oy, "visible": s.mask[i],
                           "shape": s.looks[s.node_style[i] as usize].shape})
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
                   "visibleCount": s.mask.iter().filter(|&&b| b).count(), "k": s.view.k,
                   "mode": s.mode.as_str(), "layout": s.layout_kind(), "depth": s.depth, "bundled": s.bundle.is_some() && s.bundle_on,
                   "bundleOn": s.bundle_on, "rings": s.radial.rings.len(),
                   "ringRadii": s.radial.rings.iter().map(|r| r.1).collect::<Vec<_>>(),
                   "rowYs": s.hier.rows.iter().map(|r| r.1).collect::<Vec<_>>(),
                   "rowLevels": s.hier.rows.iter().map(|r| r.0).collect::<Vec<_>>(),
                   "centre": if s.radial.fx.active { json!(s.graph.nodes[s.radial.fx.centre].id) }
                       else if s.hier.fx.active { json!(s.graph.nodes[s.hier.fx.centre].id) } else { json!(null) }})
        });
        js_sys::JSON::parse(&v.to_string()).unwrap_or(JsValue::NULL)
    });
    // Cheap state for sampling tools (browse-feedback `stateExpr`, ~10x/s): no edges, only visible nodes as {id,x,y} in page px.
    let state = Closure::<dyn Fn() -> JsValue>::new(move || {
        let v = ctx.sim.with_value(|s| {
            let rect = s.canvas.as_ref().map(|c| c.get_bounding_client_rect());
            let (ox, oy) = rect.map(|r| (r.left(), r.top())).unwrap_or((0.0, 0.0));
            let nodes: Vec<_> = (0..s.graph.nodes.len())
                .filter(|&i| s.mask[i])
                .map(|i| {
                    let (sx, sy) = s.to_screen(s.layout.pos[i]);
                    json!({"id": s.graph.nodes[i].id, "x": (sx + ox).round(), "y": (sy + oy).round()})
                })
                .collect();
            json!({"mode": s.mode.as_str(), "selected": s.selected.map(|i| s.graph.nodes[i].id.clone()), "depth": s.depth,
                   "visibleCount": nodes.len(), "settled": s.layout.is_settled(), "nodes": nodes})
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
    let _ = js_sys::Reflect::set(&o, &"state".into(), state.as_ref());
    snapshot.forget();
    state.forget();
    settle.forget();
    if let Some(w) = web_sys::window() {
        let _ = js_sys::Reflect::set(&w, &"__sgui".into(), &o);
    }
}

/// The shared canvas.
#[component]
pub fn GraphCanvas() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let node_ref = NodeRef::<html::Canvas>::new();
    Effect::new(move |_| {
        if let Some(canvas) = node_ref.get() {
            ctx.sim.update_value(|s| {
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
        ctx.hover.set(None); // no card while pressing (select / drag / pan)
        if hit.is_some() {
            ctx.select(hit); // may re-layout (radial / depth filter), so before the drag starts
        }
        ctx.sim.update_value(|s| {
            s.auto_fit = false;
            // Radial layouts are fixed: pressing a node only selects it, dragging pans like on the background.
            let node = hit.filter(|_| !s.fixed());
            s.press = Some(Press {
                node,
                on_bg: hit.is_none(),
                last: (x, y),
                moved: false,
            });
            if let Some(i) = node {
                s.layout.drag_start(i);
            }
        });
    };
    let mv = move |ev: web_sys::PointerEvent| {
        let (x, y) = pos(&ev);
        // `Some(hit)` when no button is pressed (plain hover), else the press moves.
        let hovered = ctx.sim.try_update_value(|s| {
            let Some(p) = s.press.as_mut() else {
                let h = s.hit(x, y);
                if h != s.hover {
                    s.hover = h;
                    s.dirty = true;
                }
                return Some(h);
            };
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
                    s.user_view = true;
                    s.view.tx += dx;
                    s.view.ty += dy;
                    s.dirty = true;
                }
            }
            None
        });
        if let Some(Some(h)) = hovered {
            ctx.set_hover(h);
        }
    };
    let leave = move |_ev: web_sys::PointerEvent| {
        ctx.sim.update_value(|s| {
            if s.press.is_none() && s.hover.take().is_some() {
                s.dirty = true;
            }
        });
        ctx.hover.set(None);
    };
    let up = move |_ev: web_sys::PointerEvent| {
        let clicked_bg = ctx
            .sim
            .try_update_value(|s| {
                s.layout.drag_end();
                s.press.take().is_some_and(|p| p.on_bg && !p.moved)
            })
            .unwrap_or_default();
        if clicked_bg {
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
            s.user_view = true;
            s.view.k = k;
            s.view.tx = x - w[0] * k;
            s.view.ty = y - w[1] * k;
            s.dirty = true;
        });
        ctx.set_hover(ctx.sim.with_value(|s| s.hit(x, y)));
    };
    view! {
        <canvas data-testid="canvas" node_ref=node_ref on:pointerdown=down on:pointermove=mv
            on:pointerup=up on:pointercancel=up on:pointerleave=leave on:wheel=wheel></canvas>
    }
}
