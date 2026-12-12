//! 04 Swimlane/Clustered: nodes grouped by type into soft hulls, cluster attraction, legend toggles types.
//! Hulls are drawn on overlay canvases underneath the shared canvas; attraction nudges the layout while it settles.
use super::Variant;
use leptos::{html, prelude::*};
use sgui_web::{
    ctx::{Ctx, Sim, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};
use std::{cell::RefCell, collections::BTreeMap, f64::consts::PI, rc::Rc};
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

const CSS: &str = include_str!("v04.css");
const PULL: f64 = 0.2;

pub fn variant() -> Variant {
    Variant { id: "v04", name: "Clusters", view }
}

fn hull(mut p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    p.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut h: Vec<[f64; 2]> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let it: Box<dyn Iterator<Item = &[f64; 2]>> = if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for &q in it {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

/// Pull every node toward its type's anchor (largest type in the middle, the others on a ring around it),
/// fading with the layout's alpha so nothing moves once settled.
fn rms(s: &Sim) -> f64 {
    (s.layout.pos.iter().map(|p| p[0] * p[0] + p[1] * p[1]).sum::<f64>() / s.layout.pos.len().max(1) as f64).sqrt()
}

fn attract(s: &mut Sim, ring_r: f64) {
    if s.layout.is_settled() || s.layout.pos.is_empty() {
        return;
    }
    let a = s.layout.alpha() * PULL;
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &s.graph.nodes {
        *count.entry(n.ty.as_str()).or_default() += 1;
    }
    let mut order: Vec<_> = count.into_iter().collect();
    order.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
    let ring = (order.len().max(2) - 1) as f64;
    let anchor: BTreeMap<&str, [f64; 2]> = order
        .iter()
        .enumerate()
        .map(|(k, (ty, _))| {
            let ang = 2.0 * PI * (k as f64 - 1.0) / ring;
            (*ty, if k == 0 { [0.0, 0.0] } else { [ring_r * ang.cos(), ring_r * ang.sin()] })
        })
        .collect();
    let dragged = s.layout.dragged();
    for (i, n) in s.graph.nodes.iter().enumerate() {
        if Some(i) == dragged {
            continue;
        }
        let c = anchor[n.ty.as_str()];
        s.layout.pos[i][0] += (c[0] - s.layout.pos[i][0]) * a;
        s.layout.pos[i][1] += (c[1] - s.layout.pos[i][1]) * a;
    }
    s.dirty = true;
}

fn draw(s: &Sim, hc: &CanvasRenderingContext2d, lc: &CanvasRenderingContext2d, w: f64, h: f64) {
    hc.clear_rect(0.0, 0.0, w, h);
    lc.clear_rect(0.0, 0.0, w, h);
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, n) in s.graph.nodes.iter().enumerate().filter(|(i, _)| s.mask[*i]) {
        groups.entry(n.ty.as_str()).or_default().push(i);
    }
    lc.set_font("600 13px system-ui, sans-serif");
    lc.set_text_align("center");
    hc.set_line_join("round");
    // Big clusters first so small ones stay visible on top.
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, idx)| std::cmp::Reverse(idx.len()));
    for (ty, idx) in groups {
        let color = s.mapping.style(ty).color;
        let pad = (s.layout.params.node_radius + 14.0) * s.view.k;
        let mut pts: Vec<[f64; 2]> = idx
            .iter()
            .map(|&i| {
                let (x, y) = s.to_screen(s.layout.pos[i]);
                [x, y]
            })
            .collect();
        if pts.len() >= 8 {
            // Trim outliers so one far-flung node does not stretch the hull across the canvas.
            let n = pts.len() as f64;
            let c = pts.iter().fold([0.0, 0.0], |a, q| [a[0] + q[0] / n, a[1] + q[1] / n]);
            let mut d: Vec<f64> = pts.iter().map(|q| (q[0] - c[0]).hypot(q[1] - c[1])).collect();
            d.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let cut = d[d.len() * 3 / 4] * 1.5;
            pts.retain(|q| (q[0] - c[0]).hypot(q[1] - c[1]) <= cut);
        }
        let poly = hull(pts);
        hc.set_fill_style_str(&color);
        hc.set_stroke_style_str(&color);
        hc.set_line_width(2.0 * pad);
        hc.begin_path();
        if poly.len() == 1 {
            let _ = hc.arc(poly[0][0], poly[0][1], pad, 0.0, 2.0 * PI);
        } else {
            for (k, q) in poly.iter().enumerate() {
                if k == 0 {
                    hc.move_to(q[0], q[1]);
                } else {
                    hc.line_to(q[0], q[1]);
                }
            }
            hc.close_path();
        }
        hc.fill();
        if poly.len() > 1 {
            hc.stroke();
        }
        let top = poly.iter().fold(f64::MAX, |m, q| m.min(q[1]));
        let cx = poly.iter().map(|q| q[0]).sum::<f64>() / poly.len() as f64;
        if idx.len() < 3 {
            continue;
        }
        lc.set_fill_style_str(&color);
        let _ = lc.fill_text(&format!("{ty} ({})", idx.len()), cx, top - pad - 6.0);
    }
}

type RafCb = Rc<RefCell<Option<Closure<dyn FnMut()>>>>;

fn start(ctx: Ctx, hulls: HtmlCanvasElement, labels: HtmlCanvasElement) {
    let get = |c: &HtmlCanvasElement| {
        c.get_context("2d")
            .ok()
            .flatten()
            .and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok())
    };
    let (Some(hc), Some(lc)) = (get(&hulls), get(&labels)) else { return };
    let f: RafCb = Rc::new(RefCell::new(None));
    let g = f.clone();
    let mut seen = None;
    let mut ring_r = 100.0;
    *g.borrow_mut() = Some(Closure::new(move || {
        if !hulls.is_connected() {
            f.borrow_mut().take();
            return;
        }
        let dpr = web_sys::window().map(|w| w.device_pixel_ratio()).unwrap_or(1.0);
        let (w, h) = (hulls.client_width() as f64, hulls.client_height() as f64);
        let (pw, ph) = ((w * dpr) as u32, (h * dpr) as u32);
        for c in [&hulls, &labels] {
            if c.width() != pw || c.height() != ph {
                c.set_width(pw);
                c.set_height(ph);
            }
        }
        ctx.sim.update_value(|s| {
            // `Sim::new` settles without attraction; re-heat once per loaded graph so it animates into clusters.
            let key = (s.graph.nodes.len(), s.graph.edges.len(), s.graph.nodes.first().map(|n| n.id.clone()));
            if seen.as_ref() != Some(&key) {
                seen = Some(key);
                ring_r = 1.0 * rms(s);
                s.layout.reheat();
            }
            attract(s, ring_r);
        });
        let _ = hc.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        let _ = lc.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        ctx.sim.with_value(|s| draw(s, &hc, &lc, w, h));
        if let Some(win) = web_sys::window() {
            let _ = win.request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref());
        }
    }));
    if let Some(win) = web_sys::window() {
        let _ = win.request_animation_frame(g.borrow().as_ref().unwrap().as_ref().unchecked_ref());
    }
}

fn view() -> AnyView {
    let ctx = expect_context::<Ctx>();
    let hulls = NodeRef::<html::Canvas>::new();
    let labels = NodeRef::<html::Canvas>::new();
    Effect::new(move |_| {
        if let (Some(h), Some(l)) = (hulls.get(), labels.get()) {
            start(ctx, h, l);
        }
    });
    // Types switched off in the legend; cleared whenever the filter is cleared elsewhere.
    let off = RwSignal::new(Vec::<String>::new());
    Effect::new(move |_| {
        if ctx.filter_text.get().is_empty() && !off.get_untracked().is_empty() {
            off.set(vec![]);
        }
    });
    let toggle = move |ty: String| {
        off.update(|o| match o.iter().position(|t| *t == ty) {
            Some(p) => {
                o.remove(p);
            }
            None => o.push(ty),
        });
        let o = off.get_untracked();
        if o.is_empty() {
            ctx.filter_text.set(String::new());
            ctx.apply_filter("");
        } else {
            let on: Vec<String> = ctx.node_types.get_untracked().into_iter().filter(|t| !o.contains(t)).collect();
            let text = serde_json::json!({"op": "type", "types": on}).to_string();
            ctx.filter_text.set(text.clone());
            ctx.apply_filter(&text);
        }
    };
    let legend = move || {
        ctx.node_types
            .get()
            .into_iter()
            .map(|ty| {
                let (color, n) = ctx.sim.with_value(|s| {
                    (s.mapping.style(&ty).color, s.graph.nodes.iter().filter(|x| x.ty == ty).count())
                });
                let (t1, t2) = (ty.clone(), ty.clone());
                view! { <button class:off=move || off.get().contains(&t1) on:click=move |_| toggle(t2.clone())>
                    <span class="sw" style=format!("background:{color}")></span>{ty}<span class="n">{n}</span></button> }
            })
            .collect_view()
    };
    view! {
        <style>{CSS}</style>
        <div class="body v04">
            <div class="side"><FilterPanel/><PathPanel/></div>
            <div class="stage">
                <canvas class="hulls" node_ref=hulls></canvas>
                <canvas class="hull-labels" node_ref=labels></canvas>
                <GraphCanvas style=Style { arrows: false, node_scale: 1.0, ..Style::default() }/>
                <div class="legend"><h4>"Clusters by type"</h4>{legend}</div>
            </div>
            <div class="side right"><LlmPanel/><ParamsPanel/><SelectionPanel/><ConstraintsPanel/></div>
        </div>
    }
    .into_any()
}
