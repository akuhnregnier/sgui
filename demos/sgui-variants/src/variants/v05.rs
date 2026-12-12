//! 05 Radial focus: the selected node sits in the centre, its neighbours on concentric rings by BFS depth.
//! Only the rings up to the depth slider are visible. Deselecting restores the force layout.
use super::Variant;
use leptos::prelude::*;
use sgui_web::{
    ctx::{Ctx, Sim, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::GraphCanvas,
};
use std::f64::consts::TAU;

pub fn variant() -> Variant {
    Variant { id: "v05", name: "Radial focus", view }
}

#[derive(Default)]
struct Radial {
    active: bool,
    /// Mask as set by the filter (the radial depth restriction is applied on top of it).
    base: Vec<bool>,
    /// The mask this variant last wrote; a different `sim.mask` means the filter changed it.
    applied: Vec<bool>,
    /// Force-layout positions to restore on deselect.
    saved: Vec<[f64; 2]>,
    key: (String, usize),
    pending_fit: bool,
    centre: usize,
    rings: Vec<f64>,
}

#[derive(Clone, Default, PartialEq)]
struct Geo {
    k: f64,
    tx: f64,
    ty: f64,
    cx: f64,
    cy: f64,
    rings: Vec<f64>,
}

/// BFS depths from `c` through `base`-visible nodes (`usize::MAX` = unreached) and BFS parents.
fn bfs(s: &Sim, c: usize, base: &[bool]) -> (Vec<usize>, Vec<usize>) {
    let adj = s.graph.adjacency();
    let n = adj.len();
    let (mut depth, mut parent) = (vec![usize::MAX; n], vec![usize::MAX; n]);
    depth[c] = 0;
    let mut q = std::collections::VecDeque::from([c]);
    while let Some(u) = q.pop_front() {
        for &v in adj[u].iter().filter(|&&v| base[v]) {
            if depth[v] == usize::MAX {
                depth[v] = depth[u] + 1;
                parent[v] = u;
                q.push_back(v);
            }
        }
    }
    (depth, parent)
}

/// Put `c` at the origin and every other node on a ring by depth (unreached nodes on the outermost
/// ring). Rings are widened until no two nodes can overlap. Returns the world radius per ring.
fn place(s: &mut Sim, c: usize, depth: &[usize], parent: &[usize]) -> Vec<f64> {
    let n = depth.len();
    let maxd = depth.iter().filter(|&&d| d != usize::MAX).max().copied().unwrap_or(0);
    let pad = s.layout.params.padding.max(1.0);
    let rad: Vec<f64> = (0..n).map(|i| s.radius(i).max(s.layout.radii[i])).collect();
    let rmax = rad.iter().copied().fold(0.0, f64::max);
    let gap = (s.layout.params.link_distance * 1.2).max(70.0).max(2.0 * rmax + pad + 8.0);
    let slot = |i: usize| 2.0 * rad[i] + pad + 6.0;
    let mut ang = vec![0.0f64; n];
    s.layout.pos[c] = [0.0, 0.0];
    let (mut prev, mut radii) = (0.0, vec![]);
    for d in 1..=maxd + 1 {
        let mut ring: Vec<usize> = (0..n)
            .filter(|&i| i != c && if d <= maxd { depth[i] == d } else { depth[i] == usize::MAX })
            .collect();
        if ring.is_empty() {
            continue;
        }
        let key = |i: usize| -> f64 { if parent[i] == usize::MAX || parent[i] == c { 0.0 } else { ang[parent[i]] } };
        ring.sort_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
        let m = ring.len() as f64;
        let total: f64 = ring.iter().map(|&i| slot(i)).sum();
        let widest = ring.iter().map(|&i| slot(i)).fold(0.0, f64::max);
        let chord = if m > 1.0 { widest / (2.0 * (std::f64::consts::PI / m).sin()) } else { 0.0 };
        let r = (prev + gap).max(total / TAU * 1.05).max(chord);
        let off = key(ring[0]);
        for (j, &i) in ring.iter().enumerate() {
            let a = off + TAU * j as f64 / m;
            ang[i] = a;
            s.layout.pos[i] = [r * a.cos(), r * a.sin()];
        }
        prev = r;
        if d <= maxd {
            radii.push(r);
        }
    }
    // Make the layout consider itself settled without moving anything (forces off).
    let saved = s.layout.params.clone();
    let mut p = saved.clone();
    (p.charge, p.link_strength, p.center_strength, p.alpha_decay) = (0.0, 0.0, 0.0, 0.3);
    s.layout.params = p;
    s.layout.settle(60);
    s.layout.params = saved;
    s.dirty = true;
    radii
}

fn refresh(
    ctx: Ctx,
    st: StoredValue<Radial, LocalStorage>,
    depth_sig: RwSignal<usize>,
    manual: bool,
    pressing: bool,
    counts: RwSignal<Vec<usize>>,
) {
    let mut max_depth = depth_sig.get_untracked();
    let sel = ctx.selected.get_untracked();
    let params = ctx.params.get_untracked();
    let ready = ctx.ready.get_untracked();
    st.update_value(|r| {
        if !ready {
            *r = Radial::default();
            counts.set(vec![]);
            return;
        }
        ctx.sim.update_value(|s| {
            if r.active && s.mask != r.applied {
                r.base = s.mask.clone(); // the filter wrote a new mask
                r.key.1 = usize::MAX; // forces re-layout and refit
            }
            let Some(c) = s.selected else {
                if r.active {
                    r.active = false;
                    s.mask = std::mem::take(&mut r.base);
                    if r.saved.len() == s.layout.pos.len() {
                        s.layout.pos = std::mem::take(&mut r.saved);
                    }
                    r.rings.clear();
                    s.needs_fit = true;
                    s.dirty = true;
                    counts.set(vec![]);
                }
                r.key = (String::new(), max_depth);
                return;
            };
            s.layout.params = params;
            if !r.active {
                r.active = true;
                r.base = s.mask.clone();
                r.saved = s.layout.pos.clone();
            }
            let (depth, parent) = bfs(s, c, &r.base);
            if !manual {
                // Auto depth: as deep as keeps the focus view readable (<= 70 nodes), at least 1.
                let within = |d: usize| depth.iter().filter(|&&x| x <= d).count();
                let deepest = depth.iter().filter(|&&x| x != usize::MAX).max().copied().unwrap_or(1);
                let auto = (1..=4.min(deepest.max(1))).rev().find(|&d| within(d) <= 70).unwrap_or(1);
                if auto != max_depth {
                    max_depth = auto;
                    depth_sig.set(auto);
                }
            }
            let radii = place(s, c, &depth, &parent);
            let key = (sel, max_depth);
            r.pending_fit |= key != r.key;
            r.key = key;
            s.mask = (0..depth.len()).map(|i| r.base[i] && depth[i] <= max_depth).collect();
            r.applied = s.mask.clone();
            r.centre = c;
            r.rings = radii.into_iter().take(max_depth).collect();
            if r.pending_fit && !pressing {
                r.pending_fit = false;
                s.needs_fit = true;
            }
            let mut cnt = vec![0usize; max_depth + 1];
            depth.iter().filter(|&&d| d <= max_depth).for_each(|&d| cnt[d] += 1);
            counts.set(cnt);
        });
    });
}

fn pump(ctx: Ctx, st: StoredValue<Radial, LocalStorage>, geo: RwSignal<Geo>, alive: StoredValue<bool, LocalStorage>) {
    if alive.try_get_value() != Some(true) {
        return;
    }
    let g = ctx.sim.with_value(|s| {
        st.with_value(|r| {
            let c = if r.active { s.layout.pos.get(r.centre).copied().unwrap_or_default() } else { [0.0; 2] };
            Geo { k: s.view.k, tx: s.view.tx, ty: s.view.ty, cx: c[0], cy: c[1], rings: r.rings.clone() }
        })
    });
    if geo.with_untracked(|o| *o != g) {
        geo.set(g);
    }
    request_animation_frame(move || pump(ctx, st, geo, alive));
}

fn view() -> AnyView {
    let ctx = expect_context::<Ctx>();
    let depth = RwSignal::new(2usize);
    let redo = RwSignal::new(0u32);
    let counts = RwSignal::new(Vec::<usize>::new());
    let st = StoredValue::new_local(Radial::default());
    let pressing = StoredValue::new_local(false);
    let manual = StoredValue::new_local(false);
    let geo = RwSignal::new(Geo::default());

    Effect::new(move |_| {
        ctx.selected.track();
        ctx.visible.track();
        ctx.ready.track();
        ctx.params.track();
        redo.track();
        depth.track();
        refresh(ctx, st, depth, manual.get_value(), pressing.get_value(), counts);
    });

    // Overlay geometry follows the shared canvas view every frame.
    let alive = StoredValue::new_local(true);
    on_cleanup(move || alive.set_value(false));
    pump(ctx, st, geo, alive);

    let style = Style { node_scale: 1.15, ..Style::default() };
    let on_down = move |_| {
        if ctx.sim.with_value(|s| s.press.as_ref().is_some_and(|p| p.node.is_some())) {
            pressing.set_value(true);
        }
    };
    let on_up = move |_| {
        if pressing.get_value() {
            pressing.set_value(false);
            redo.update(|n| *n += 1);
        }
    };
    let circles = move || {
        let g = geo.get();
        g.rings
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let (cx, cy, rr) = (g.cx * g.k + g.tx, g.cy * g.k + g.ty, r * g.k);
                view! {
                    <circle cx=cx cy=cy r=rr class="ring"/>
                    <text x=cx y=cy - rr - 4.0 class="ring-label">{format!("depth {}", i + 1)}</text>
                }
            })
            .collect_view()
    };
    view! {
        <div class="body v05">
            <style>{CSS}</style>
            <div class="side">
                <div class="focus-card">
                    <div class="focus-title">"Focus"</div>
                    <div class="focus-name">{move || {
                        let s = ctx.selected.get();
                        if s.is_empty() { "click a node to focus it".to_string() } else { s }
                    }}</div>
                    <label class="depth-row">"Depth"<span class="pill">{move || depth.get()}</span>
                        <input type="range" min="1" max="6" step="1" prop:value=move || depth.get()
                            on:input=move |ev| {
                            manual.set_value(true);
                            depth.set(event_target_value(&ev).parse().unwrap_or(2));
                        } /></label>
                    <div class="depth-counts">{move || counts.get().into_iter().enumerate().map(|(d, n)| view! {
                        <span class="chip">{if d == 0 { "focus".to_string() } else { format!("d{d}: {n}") }}</span>
                    }).collect_view()}</div>
                </div>
                <FilterPanel/><PathPanel/>
            </div>
            <div class="stage" on:pointerdown=on_down on:pointerup=on_up on:pointercancel=on_up>
                <GraphCanvas style=style/>
                <svg class="rings">{circles}</svg>
            </div>
            <div class="side right"><SelectionPanel/><ConstraintsPanel/><LlmPanel/><ParamsPanel/></div>
        </div>
    }
    .into_any()
}

const CSS: &str = r#"
.v05 .rings { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; overflow: hidden; }
.v05 .ring { fill: none; stroke: var(--accent); stroke-opacity: .35; stroke-dasharray: 4 6; stroke-width: 1.2; }
.v05 .ring-label { fill: var(--accent); fill-opacity: .8; font-size: 10px; text-anchor: middle; letter-spacing: .06em; text-transform: uppercase; }
.v05 .focus-card { border: 1px solid var(--border); border-radius: 8px; padding: 8px 10px; margin-bottom: 8px; background: color-mix(in srgb, var(--accent) 7%, var(--panel)); }
.v05 .focus-title { font-size: 11px; text-transform: uppercase; letter-spacing: .08em; color: var(--muted); }
.v05 .focus-name { font-weight: 600; word-break: break-all; margin: 2px 0 6px; }
.v05 .depth-row { display: grid; grid-template-columns: 1fr auto; }
.v05 .depth-row input { grid-column: 1 / 3; }
.v05 .depth-counts { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 6px; }
.v05 .chip { font-size: 11px; padding: 1px 7px; border-radius: 999px; border: 1px solid var(--border); color: var(--muted); }
"#;
