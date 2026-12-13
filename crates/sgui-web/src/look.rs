//! Node type looks: a colour-blind-safe colour (Okabe-Ito, with light/dark variants) paired with a distinct
//! shape per type, so types are distinguishable by colour alone and by shape alone. Types come from the
//! graph (and the mapping's type list); unknown types get the next free colour/shape.
use leptos::prelude::*;
use sgui_core::{Graph, Mapping};
use std::{
    collections::HashMap,
    f64::consts::{FRAC_1_SQRT_2, PI},
    sync::OnceLock,
};

pub const SHAPES: [&str; 12] = [
    "circle",
    "square",
    "diamond",
    "triangle",
    "hexagon",
    "cross",
    "triangle-down",
    "star",
    "pentagon",
    "x",
    "triangle-left",
    "triangle-right",
];

/// Okabe-Ito colours; the light set darkens yellow/grey, the dark set lightens blue (contrast on #1c1f26).
const LIGHT: [&str; 8] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#E69F00", "#56B4E9", "#B5A400", "#6B7280",
];
const DARK: [&str; 8] = [
    "#4B9BDB", "#E8702A", "#1FB98C", "#D98BB8", "#E69F00", "#56B4E9", "#F0E442", "#9AA3AF",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub light: &'static str,
    pub dark: &'static str,
    pub shape: &'static str,
    pub count: usize,
}

impl Look {
    pub fn color(&self, dark: bool) -> &'static str {
        if dark {
            self.dark
        } else {
            self.light
        }
    }
}

/// One look per node type present in `g` plus the per-node index into that list. Types listed in the mapping
/// are ranked first (mapping order, their preferred shape if still free), the rest follow in name order. Colours
/// cycle through the 8-colour palette by rank; the first 12 types get 12 distinct shapes too, later ones shift the
/// shape so (colour, shape) pairs stay mostly unique.
pub fn assign(g: &Graph, m: &Mapping) -> (Vec<Look>, Vec<u16>) {
    let present = g.node_types();
    let known: Vec<&String> = m.styles.keys().collect();
    let mut order: Vec<(usize, String)> = vec![];
    let mut extra = known.len();
    for t in &present {
        match known.iter().position(|k| *k == t) {
            Some(i) => order.push((i, t.clone())),
            None => {
                order.push((extra, t.clone()));
                extra += 1;
            }
        }
    }
    order.sort();
    let mut used = [false; SHAPES.len()];
    let mut looks: Vec<Look> = vec![];
    for (rank, (_, name)) in order.into_iter().enumerate() {
        let pref = m
            .styles
            .get(&name)
            .and_then(|s| SHAPES.iter().position(|x| *x == s.shape));
        let si = pref
            .filter(|&p| !used[p])
            .or_else(|| (0..SHAPES.len()).find(|&p| !used[p]))
            .unwrap_or((rank + rank / 8) % SHAPES.len());
        used[si] = true;
        looks.push(Look {
            name,
            light: LIGHT[rank % 8],
            dark: DARK[rank % 8],
            shape: SHAPES[si],
            count: 0,
        });
    }
    let idx = g
        .nodes
        .iter()
        .map(|n| looks.iter().position(|l| l.name == n.ty).unwrap_or(0) as u16)
        .collect::<Vec<_>>();
    for &i in &idx {
        looks[i as usize].count += 1;
    }
    looks.sort_by(|a, b| b.count.cmp(&a.count).then(a.name.cmp(&b.name)));
    // Re-map per-node indices after sorting for the legend.
    let idx = g
        .nodes
        .iter()
        .map(|n| looks.iter().position(|l| l.name == n.ty).unwrap_or(0) as u16)
        .collect();
    (looks, idx)
}

/// Looks for `names` that may include types absent from the graph (glossary). Looks in `present` (the legend's)
/// are returned unchanged; each absent name, in the order given, takes the next rank after the present ones
/// (colour `rank % 8`) and its mapping shape if still free, else the first free shape, else the `assign` shift.
/// Deterministic, and never changes a present type's look.
pub fn extend(present: &[Look], names: &[String], m: &Mapping) -> Vec<Look> {
    let mut used = [false; SHAPES.len()];
    for l in present {
        if let Some(p) = SHAPES.iter().position(|x| *x == l.shape) {
            used[p] = true;
        }
    }
    let mut rank = present.len();
    names
        .iter()
        .map(|name| {
            if let Some(l) = present.iter().find(|l| &l.name == name) {
                return l.clone();
            }
            let pref = m
                .styles
                .get(name)
                .and_then(|s| SHAPES.iter().position(|x| *x == s.shape));
            let si = pref
                .filter(|&p| !used[p])
                .or_else(|| (0..SHAPES.len()).find(|&p| !used[p]))
                .unwrap_or((rank + rank / 8) % SHAPES.len());
            used[si] = true;
            let l = Look {
                name: name.clone(),
                light: LIGHT[rank % 8],
                dark: DARK[rank % 8],
                shape: SHAPES[si],
                count: 0,
            };
            rank += 1;
            l
        })
        .collect()
}

fn poly(n: usize, rot: f64, scale: f64) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let a = rot + 2.0 * PI * k as f64 / n as f64;
            (scale * a.cos(), scale * a.sin())
        })
        .collect()
}

/// Unit polygon (circumradius ~1, area-balanced across shapes) of a shape; empty for `circle`.
pub fn unit(shape: &str) -> &'static [(f64, f64)] {
    static T: OnceLock<HashMap<&'static str, Vec<(f64, f64)>>> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mut m = HashMap::new();
        m.insert("square", poly(4, PI / 4.0, 1.3));
        m.insert("diamond", poly(4, 0.0, 1.35));
        m.insert("triangle", poly(3, -PI / 2.0, 1.4));
        m.insert("triangle-down", poly(3, PI / 2.0, 1.4));
        m.insert("hexagon", poly(6, 0.0, 1.1));
        m.insert("pentagon", poly(5, -PI / 2.0, 1.2));
        m.insert("triangle-left", poly(3, PI, 1.4));
        m.insert("triangle-right", poly(3, 0.0, 1.4));
        let (a, b) = (1.3, 0.42);
        m.insert(
            "cross",
            vec![
                (-b, -a),
                (b, -a),
                (b, -b),
                (a, -b),
                (a, b),
                (b, b),
                (b, a),
                (-b, a),
                (-b, b),
                (-a, b),
                (-a, -b),
                (-b, -b),
            ],
        );
        let x = m["cross"]
            .iter()
            .map(|(px, py)| ((px - py) * FRAC_1_SQRT_2, (px + py) * FRAC_1_SQRT_2))
            .collect();
        m.insert("x", x);
        let star = (0..10)
            .map(|k| {
                let a = -PI / 2.0 + PI * k as f64 / 5.0;
                let r = if k % 2 == 0 { 1.45 } else { 0.62 };
                (r * a.cos(), r * a.sin())
            })
            .collect();
        m.insert("star", star);
        m
    });
    t.get(shape).map(Vec::as_slice).unwrap_or(&[])
}

/// The filled shape of a glyph in unit coordinates (centre 0,0, about radius 1): the one drawing used by the
/// legend, the glossary and its diagrams.
pub fn glyph_body(shape: &'static str, color: Signal<&'static str>) -> AnyView {
    match unit(shape) {
        [] => view! { <circle cx="0" cy="0" r="1" fill=move || color.get() class="glyph-shape"/> }.into_any(),
        pts => {
            let p = pts
                .iter()
                .map(|(x, y)| format!("{x:.3},{y:.3}"))
                .collect::<Vec<_>>()
                .join(" ");
            view! { <polygon points=p fill=move || color.get() class="glyph-shape"/> }.into_any()
        }
    }
}

/// A legend/inline glyph for a type, drawn with the same geometry as the canvas.
#[component]
pub fn Glyph(shape: &'static str, #[prop(into)] color: Signal<&'static str>) -> impl IntoView {
    let body = glyph_body(shape, color);
    view! { <svg class="glyph" width="16" height="16" viewBox="-1.6 -1.6 3.2 3.2" data-shape=shape aria-hidden="true">{body}</svg> }
}
