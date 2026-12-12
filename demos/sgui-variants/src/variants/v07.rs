//! Blueprint: technical-drawing look, monospaced, edge-type colour + dash encoding with a legend that filters edge types.
use super::Variant;
use leptos::prelude::*;
use sgui_core::Edge;
use sgui_web::{
    ctx::{Ctx, Ctx2d, Labels, Painter, Sim, Style},
    panels::{ConstraintsPanel, FilterPanel, LlmPanel, ParamsPanel, PathPanel, SelectionPanel},
    render::{shape_path, GraphCanvas},
};
use std::{cell::RefCell, collections::HashSet};
use wasm_bindgen::JsValue;

pub fn variant() -> Variant {
    Variant { id: "v07", name: "Blueprint", view }
}

const CSS: &str = r#"
.v07 { --bg:#e9f1fb; --panel:#f4f8fd; --fg:#0c2d5a; --muted:#4a6a96; --border:#9db6d8; --accent:#0b5fd0;
  font-family: ui-monospace, "SF Mono", Menlo, Consolas, monospace; font-size: 12px; color: var(--fg); }
:root[data-theme="dark"] .v07 { --bg:#0b2545; --panel:#0e2d52; --fg:#cfe6ff; --muted:#86a9d4; --border:#2c5688; --accent:#6fc3ff; }
.v07 details { border-radius: 0; border-style: dashed; }
.v07 summary { text-transform: uppercase; letter-spacing: .08em; font-size: 11px; }
.v07 input, .v07 select, .v07 textarea, .v07 button { border-radius: 0; }
.v07 .legend button { display: flex; width: 100%; align-items: center; gap: 8px; margin: 3px 0; text-align: left; background: transparent; }
.v07 .legend button.off { opacity: .4; text-decoration: line-through; }
.v07 .legend svg { flex: none; }
"#;

const INK_LIGHT: [&str; 8] = [
    "#0b5fd0", "#c2410c", "#0f766e", "#7e22ce", "#b45309", "#be123c", "#3f6212", "#0e7490",
];
const INK_DARK: [&str; 8] = [
    "#6fc3ff", "#ffb066", "#5eead4", "#d8b4fe", "#fde047", "#fda4af", "#bef264", "#67e8f9",
];
const DASHES: [&[f64]; 5] = [&[], &[7.0, 4.0], &[2.0, 3.0], &[10.0, 3.0, 2.0, 3.0], &[14.0, 4.0, 2.0, 4.0, 2.0, 4.0]];

thread_local! {
    /// Edge types of the current graph (sorted; index decides colour + dash) and the ones the legend switched off.
    static TYPES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static HIDDEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

fn type_index(ty: &str) -> usize {
    TYPES.with_borrow(|t| t.iter().position(|x| x == ty)).unwrap_or(0)
}
fn ink(i: usize, dark: bool) -> &'static str {
    (if dark { INK_DARK } else { INK_LIGHT })[i % 8]
}
fn dash(i: usize) -> &'static [f64] {
    DASHES[(i / 8 + i) % DASHES.len()]
}
fn set_dash(c: &Ctx2d, d: &[f64]) {
    let a = web_sys::js_sys::Array::new();
    for v in d {
        a.push(&JsValue::from_f64(*v));
    }
    let _ = c.set_line_dash(&a);
}

/// (paper, ink)
fn paper(s: &Sim) -> (&'static str, &'static str) {
    if s.dark {
        ("#0b2545", "#cfe6ff")
    } else {
        ("#e9f1fb", "#0c2d5a")
    }
}

fn backdrop(s: &Sim, c: &Ctx2d, w: f64, h: f64) {
    let (bg, ink) = paper(s);
    c.set_fill_style_str(bg);
    c.fill_rect(0.0, 0.0, w, h);
    let minor = 20.0 * s.view.k.max(0.4);
    for (step, alpha) in [(minor, 0.10), (minor * 5.0, 0.22)] {
        c.set_global_alpha(alpha);
        c.set_stroke_style_str(if s.dark { "#7fb4ff" } else { "#2f6fbf" });
        c.set_line_width(1.0);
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
    c.set_global_alpha(0.6);
    c.set_stroke_style_str(ink);
    c.stroke_rect(8.5, 8.5, w - 17.0, h - 17.0);
    c.set_global_alpha(1.0);
}

fn edge(s: &Sim, c: &Ctx2d, e: &Edge, a: (f64, f64), b: (f64, f64), hi: bool) {
    if HIDDEN.with_borrow(|h| h.contains(&e.ty)) {
        return;
    }
    let i = type_index(&e.ty);
    let col = ink(i, s.dark);
    c.save();
    c.set_stroke_style_str(col);
    c.set_global_alpha(if hi { 1.0 } else { 0.7 });
    c.set_line_width(if hi { 2.2 } else { 1.1 });
    set_dash(c, dash(i));
    c.begin_path();
    c.move_to(a.0, a.1);
    c.line_to(b.0, b.1);
    c.stroke();
    set_dash(c, &[]);
    // open "V" arrowhead, drawing-style, stopped at the node outline
    let rb = s.radius(e.to) * s.view.k * 1.2;
    let ang = (b.1 - a.1).atan2(b.0 - a.0);
    let (tx, ty) = (b.0 - rb * ang.cos(), b.1 - rb * ang.sin());
    c.begin_path();
    for d in [-0.4_f64, 0.4] {
        c.move_to(tx, ty);
        c.line_to(tx - 8.0 * (ang + d).cos(), ty - 8.0 * (ang + d).sin());
    }
    c.stroke();
    c.restore();
}

fn node(s: &Sim, c: &Ctx2d, i: usize, x: f64, y: f64, r: f64, active: bool) {
    let (bg, ink) = paper(s);
    let st = s.mapping.style(&s.graph.nodes[i].ty);
    c.save();
    shape_path(c, x, y, r, &st.shape);
    c.set_fill_style_str(bg);
    c.fill();
    c.set_global_alpha(0.22);
    c.set_fill_style_str(&st.color);
    c.fill();
    c.set_global_alpha(1.0);
    c.set_stroke_style_str(&st.color);
    c.set_line_width(if active { 2.6 } else { 1.6 });
    c.stroke();
    // centre cross, like a drawing's datum mark
    c.set_global_alpha(0.9);
    c.set_stroke_style_str(ink);
    c.set_line_width(1.0);
    let t = (r * 0.45).max(2.0);
    c.begin_path();
    c.move_to(x - t, y);
    c.line_to(x + t, y);
    c.move_to(x, y - t);
    c.line_to(x, y + t);
    c.stroke();
    if active {
        set_dash(c, &[3.0, 3.0]);
        c.set_global_alpha(1.0);
        c.begin_path();
        let _ = c.arc(x, y, r * 1.45 + 3.0, 0.0, std::f64::consts::TAU);
        c.stroke();
    }
    c.restore();
}

#[component]
fn EdgeLegend() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let hidden = RwSignal::new(Vec::<String>::new());
    Effect::new(move |_| {
        TYPES.set(ctx.edge_types.get());
        HIDDEN.with_borrow_mut(|h| h.clear());
        hidden.set(vec![]);
        ctx.sim.update_value(|s| s.dirty = true);
    });
    let toggle = move |ty: String| {
        HIDDEN.with_borrow_mut(|h| {
            if !h.remove(&ty) {
                h.insert(ty);
            }
        });
        hidden.set(HIDDEN.with_borrow(|h| h.iter().cloned().collect()));
        ctx.sim.update_value(|s| s.dirty = true);
    };
    view! {
        <details open class="legend"><summary>"Edge legend"</summary>
            {move || {
                let dark = ctx.dark();
                ctx.edge_types.get().into_iter().enumerate().map(|(i, ty)| {
                    let (t2, t3, tid) = (ty.clone(), ty.clone(), format!("legend-{ty}"));
                    let d = dash(i).iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
                    view! {
                        <button data-testid=tid title="toggle edge type"
                            class:off=move || hidden.get().contains(&t3)
                            on:click=move |_| toggle(t2.clone())>
                            <svg width="40" height="10" viewBox="0 0 40 10">
                                <line x1="1" y1="5" x2="39" y2="5" stroke=ink(i, dark) stroke-width="2" stroke-dasharray=d/>
                            </svg>
                            <span>{ty}</span>
                        </button>
                    }
                }).collect_view()
            }}
        </details>
    }
}

fn view() -> AnyView {
    let style = Style {
        labels: Labels::Always,
        painter: Painter {
            backdrop: Some(backdrop),
            edge: Some(edge),
            node: Some(node),
            label_font: Some("10px ui-monospace, Menlo, Consolas, monospace"),
            animate: false,
        },
        ..Style::default()
    };
    view! {
        <style>{CSS}</style>
        <div class="body v07">
            <div class="side"><EdgeLegend/><ParamsPanel/><FilterPanel/></div>
            <div class="stage"><GraphCanvas style=style/></div>
            <div class="side right"><LlmPanel/><PathPanel/><SelectionPanel/><ConstraintsPanel/></div>
        </div>
    }
    .into_any()
}
