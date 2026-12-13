//! Force layout on top of `fjadra` (d3-force port) with collision and neighbour-coupled drag.
use crate::model::Graph;
use fjadra::{Center, Link, ManyBody, Node, SimulationBuilder};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Params {
    pub link_distance: f64,
    pub link_strength: f64,
    /// Negative = repulsion.
    pub charge: f64,
    pub center_strength: f64,
    pub velocity_decay: f64,
    pub alpha_decay: f64,
    /// Base node radius; actual radius grows slightly with degree.
    pub node_radius: f64,
    /// Extra gap kept between nodes (collision padding).
    pub padding: f64,
    /// 0 disables collision (overlap allowed).
    pub collide: bool,
    /// Spring strength pulling neighbours of a dragged node (0..1).
    pub drag_coupling: f64,
    /// Rest length of those springs.
    pub drag_distance: f64,
    /// Arrowhead length in screen px (cosmetic: does not move the layout).
    pub arrow_size: f64,
}

/// What a `Params` field affects; decides in which modes the params panel shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamKind {
    /// Only the force simulation or node dragging uses it (hidden in the fixed radial/hierarchical layouts).
    Physics,
    /// The fixed layouts place nodes with it (ring/row spacing, node size): shown everywhere, a change re-places them.
    Layout,
    /// Only changes drawing: shown everywhere, takes effect live without moving any node.
    Display,
}

impl ParamKind {
    /// Shown in a fixed (radial / hierarchical) layout.
    pub fn in_fixed(self) -> bool {
        self != ParamKind::Physics
    }
}

impl Params {
    /// THE classification of every field (one table; the panel and the apply logic read it). A unit test checks it
    /// covers exactly the serialized fields, so a new field cannot silently default to `Physics`.
    pub const FIELDS: &'static [(&'static str, ParamKind)] = &[
        ("link_distance", ParamKind::Layout),
        ("link_strength", ParamKind::Physics),
        ("charge", ParamKind::Physics),
        ("center_strength", ParamKind::Physics),
        ("velocity_decay", ParamKind::Physics),
        ("alpha_decay", ParamKind::Physics),
        ("node_radius", ParamKind::Layout),
        ("padding", ParamKind::Layout),
        ("collide", ParamKind::Physics),
        ("drag_coupling", ParamKind::Physics),
        ("drag_distance", ParamKind::Physics),
        ("arrow_size", ParamKind::Display),
    ];

    pub fn kind(field: &str) -> ParamKind {
        Self::FIELDS
            .iter()
            .find(|(n, _)| *n == field)
            .map_or(ParamKind::Physics, |(_, k)| *k)
    }
}

impl Default for Params {
    fn default() -> Self {
        Params {
            link_distance: 70.0,
            link_strength: 0.3,
            charge: -120.0,
            center_strength: 0.05,
            velocity_decay: 0.4,
            alpha_decay: 0.03,
            node_radius: 10.0,
            padding: 4.0,
            collide: true,
            drag_coupling: 0.5,
            drag_distance: 40.0,
            arrow_size: 10.0,
        }
    }
}

/// Above this many visible nodes a drag only simulates a local region (the rest stays frozen).
const LOCAL_MIN: usize = 300;
/// Nodes in the local region of a drag (nearest to the dragged node, plus all its neighbours).
const LOCAL_NODES: usize = 220;

pub struct Layout {
    pub params: Params,
    pub pos: Vec<[f64; 2]>,
    pub radii: Vec<f64>,
    links: Vec<(usize, usize)>,
    adj: Vec<Vec<usize>>,
    /// Hidden (filtered-out) nodes are frozen and take no part in forces, collisions or separation.
    visible: Vec<bool>,
    /// Local simulation region (empty = all visible nodes are simulated). Others are frozen obstacles.
    live: Vec<bool>,
    live_epoch: u64,
    region: ([f64; 2], f64),
    alpha: f64,
    /// Extra separation passes still allowed while cooling down (bounds the final convergence).
    sep_left: usize,
    dragged: Option<usize>,
    head: Vec<u32>,
    next: Vec<u32>,
}

/// Separation passes allowed after the simulation has cooled, before giving up on perfect convergence.
const SEP_BUDGET: usize = 400;
const NIL: u32 = u32::MAX;

impl Layout {
    pub fn new(g: &Graph, params: Params) -> Self {
        let adj = g.adjacency();
        let links = g
            .edges
            .iter()
            .filter(|e| e.from != e.to)
            .map(|e| (e.from, e.to))
            .collect();
        let radii = adj
            .iter()
            .map(|a| params.node_radius + 1.5 * (a.len() as f64).sqrt())
            .collect();
        let n = g.nodes.len();
        // Deterministic phyllotaxis start.
        let pos = (0..n)
            .map(|i| {
                let r = 12.0 * (0.5 + i as f64).sqrt() * (params.link_distance / 30.0).max(1.0);
                let a = i as f64 * 2.399963;
                [r * a.cos(), r * a.sin()]
            })
            .collect();
        Layout {
            params,
            pos,
            radii,
            links,
            adj,
            visible: vec![true; n],
            live: vec![],
            live_epoch: 0,
            region: ([0.0; 2], 0.0),
            alpha: 1.0,
            sep_left: SEP_BUDGET,
            dragged: None,
            head: vec![],
            next: vec![],
        }
    }

    pub fn alpha(&self) -> f64 {
        self.alpha
    }
    pub fn is_settled(&self) -> bool {
        self.dragged.is_none() && self.alpha < 0.002
    }
    /// Local simulation region (`len == n`) while a drag or its cool-down is running; empty = everything.
    pub fn live(&self) -> &[bool] {
        &self.live
    }
    /// Changes whenever the local region is recomputed (renderers cache the frozen rest per epoch).
    pub fn live_epoch(&self) -> u64 {
        self.live_epoch
    }
    /// Re-energise (call after parameter changes).
    pub fn reheat(&mut self) {
        self.alpha = 1.0;
        self.sep_left = SEP_BUDGET;
        self.live.clear();
        self.refresh_radii();
    }

    /// Recompute node radii from `params.node_radius` without touching energy or positions.
    pub fn refresh_radii(&mut self) {
        let r = self.params.node_radius;
        for (i, a) in self.adj.iter().enumerate() {
            self.radii[i] = r + 1.5 * (a.len() as f64).sqrt();
        }
    }

    /// Mark the current positions as final: no simulation or separation runs until the next `reheat` / `set_visible`.
    /// Used to put back saved positions exactly (e.g. leaving a fixed layout).
    pub fn calm(&mut self) {
        self.dragged = None;
        self.live.clear();
        self.live_epoch += 1;
        self.alpha = 0.0;
        self.sep_left = 0;
    }

    /// Restrict the simulation to visible nodes; hidden ones are frozen. Re-separates and gently reheats.
    pub fn set_visible(&mut self, mask: &[bool]) {
        if mask.len() != self.visible.len() || mask == self.visible.as_slice() {
            return;
        }
        self.visible.copy_from_slice(mask);
        self.live.clear();
        self.live_epoch += 1;
        self.alpha = self.alpha.max(0.3);
        self.sep_left = SEP_BUDGET;
        if self.params.collide {
            self.separate(50);
        }
    }

    fn free(&self, i: usize) -> bool {
        self.visible[i] && (self.live.is_empty() || self.live[i])
    }

    /// Recompute the local region around the dragged node `d` (small graphs: everything).
    fn set_local(&mut self, d: usize) {
        self.live_epoch += 1;
        let vis: Vec<usize> = (0..self.pos.len()).filter(|&i| self.visible[i]).collect();
        if vis.len() <= LOCAL_MIN {
            self.live.clear();
            return;
        }
        let c = self.pos[d];
        let d2 = |i: usize| (self.pos[i][0] - c[0]).powi(2) + (self.pos[i][1] - c[1]).powi(2);
        let mut by: Vec<(f64, usize)> = vis.iter().map(|&i| (d2(i), i)).collect();
        let m = LOCAL_NODES.min(by.len() - 1);
        by.select_nth_unstable_by(m, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut live = vec![false; self.pos.len()];
        for &(_, i) in &by[..=m] {
            live[i] = true;
        }
        let r = by[m].0.sqrt();
        live[d] = true;
        for &a in &self.adj[d] {
            if self.visible[a] {
                live[a] = true;
            }
        }
        self.live = live;
        self.region = (c, r);
    }

    fn run(&mut self, iters: usize) {
        let n = self.pos.len();
        if n == 0 {
            return;
        }
        let p = self.params.clone();
        let fixed = self.dragged;
        // Simulated nodes: free ones, plus frozen link neighbours of free nodes (as fixed anchors).
        let mut ids: Vec<usize> = Vec::new();
        let mut local = vec![usize::MAX; n];
        let mut is_free = Vec::new();
        for (i, l) in local.iter_mut().enumerate() {
            if self.free(i) {
                *l = ids.len();
                ids.push(i);
                is_free.push(true);
            }
        }
        if !self.live.is_empty() {
            for k in 0..ids.len() {
                for &j in &self.adj[ids[k]] {
                    if self.visible[j] && local[j] == usize::MAX {
                        local[j] = ids.len();
                        ids.push(j);
                        is_free.push(false);
                    }
                }
            }
        }
        if ids.is_empty() {
            return;
        }
        let links: Vec<(usize, usize)> = self
            .links
            .iter()
            .filter(|&&(a, b)| {
                local[a] != usize::MAX && local[b] != usize::MAX && (is_free[local[a]] || is_free[local[b]])
            })
            .map(|&(a, b)| (local[a], local[b]))
            .collect();
        let nodes = ids.iter().zip(&is_free).map(|(&i, &f)| {
            let q = self.pos[i];
            if Some(i) == fixed || !f {
                Node::default().fixed_position(q[0], q[1])
            } else {
                Node::default().position(q[0], q[1])
            }
        });
        let mut sim = SimulationBuilder::default()
            .with_alpha(self.alpha)
            .with_alpha_decay(p.alpha_decay)
            .with_velocity_decay(p.velocity_decay)
            .build(nodes)
            .add_force(
                "link",
                Link::new(links).distance(p.link_distance).strength(p.link_strength),
            )
            .add_force("charge", ManyBody::new().strength(p.charge))
            .add_force("center", Center::new().strength(p.center_strength));
        if let Some(d) = fixed.filter(|&d| local[d] != usize::MAX) {
            let pairs: Vec<_> = self.adj[d]
                .iter()
                .filter(|&&j| local[j] != usize::MAX)
                .map(|&j| (local[d], local[j]))
                .collect();
            sim = sim.add_force(
                "drag",
                Link::new(pairs).distance(p.drag_distance).strength(p.drag_coupling),
            );
        }
        sim.tick(iters);
        for ((&i, &f), src) in ids.iter().zip(&is_free).zip(sim.positions()) {
            if f {
                self.pos[i] = src;
            }
        }
        for _ in 0..iters {
            self.alpha += (0.0 - self.alpha) * p.alpha_decay;
        }
        if p.collide {
            // Small sims are kept overlap-free every step; big ones converge over the following steps
            // (and are fully separated once settled).
            let passes = match (ids.len() <= 400, self.alpha < 0.05) {
                (true, _) => 30,
                (_, true) => 12,
                _ => 3,
            };
            self.separate(passes);
        }
    }

    /// One animation step (cheap enough for per-frame use). While dragging, alpha is kept warm.
    /// Callers may call this repeatedly within a time budget to settle incrementally.
    pub fn tick(&mut self) {
        if self.dragged.is_some() {
            self.alpha = self.alpha.max(0.3);
        }
        if !self.is_settled() {
            self.run(1);
            // Cooled down: keep separating (in small steps) until no overlap is left, then settle.
            if self.alpha < 0.002 && self.dragged.is_none() && self.params.collide && self.sep_left > 0 {
                self.sep_left = self.sep_left.saturating_sub(10);
                if self.separate(10) {
                    self.alpha = 0.002;
                }
            }
            if self.is_settled() {
                self.live.clear();
                self.live_epoch += 1;
            }
        }
    }

    /// Run until settled (or `max_iters`), then guarantee no overlap.
    pub fn settle(&mut self, max_iters: usize) {
        self.dragged = None;
        self.live.clear();
        self.live_epoch += 1;
        self.alpha = self.alpha.max(0.5);
        let mut left = max_iters;
        while left > 0 && !self.is_settled() {
            let step = left.min(25);
            self.run(step);
            left -= step;
        }
        if self.params.collide {
            self.separate(200);
        }
    }

    pub fn drag_start(&mut self, i: usize) {
        if i < self.pos.len() {
            self.dragged = Some(i);
            self.set_local(i);
        }
    }
    pub fn drag_to(&mut self, i: usize, x: f64, y: f64) {
        if i < self.pos.len() {
            if self.dragged != Some(i) {
                self.dragged = Some(i);
                self.set_local(i);
            }
            self.pos[i] = [x, y];
            let (c, r) = self.region;
            if !self.live.is_empty() && (x - c[0]).hypot(y - c[1]) > 0.5 * r {
                self.set_local(i);
            }
        }
    }
    pub fn drag_end(&mut self) {
        self.dragged = None;
        self.alpha = self.alpha.min(0.3);
        self.sep_left = SEP_BUDGET;
    }
    pub fn dragged(&self) -> Option<usize> {
        self.dragged
    }

    /// Number of visible node pairs closer than the sum of their radii.
    pub fn overlaps(&self) -> usize {
        let (mut head, mut next) = (vec![], vec![]);
        let cs = self.grid(&mut head, &mut next);
        let size = head.len();
        let mut c = 0;
        let mut seen: Vec<usize> = Vec::with_capacity(9);
        for i in 0..self.pos.len() {
            if !self.visible[i] {
                continue;
            }
            let (cx, cy) = Self::cell_of(self.pos[i], cs);
            seen.clear();
            for dx in -1..=1i64 {
                for dy in -1..=1i64 {
                    let h = Self::cell([((cx + dx) as f64 + 0.5) * cs, ((cy + dy) as f64 + 0.5) * cs], cs, size);
                    if seen.contains(&h) {
                        continue;
                    }
                    seen.push(h);
                    let mut jn = head[h];
                    while jn != NIL {
                        let j = jn as usize;
                        jn = next[j];
                        if j > i && self.dist(i, j) < self.radii[i] + self.radii[j] - 0.5 {
                            c += 1;
                        }
                    }
                }
            }
        }
        c
    }

    fn dist(&self, i: usize, j: usize) -> f64 {
        let (a, b) = (self.pos[i], self.pos[j]);
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    }

    fn grid(&self, head: &mut Vec<u32>, next: &mut Vec<u32>) -> f64 {
        let n = self.pos.len();
        let cs = 2.0 * self.radii.iter().cloned().fold(1.0, f64::max) + self.params.padding.max(1.0) + 1.0;
        let size = (2 * n).next_power_of_two().max(16);
        head.clear();
        head.resize(size, NIL);
        next.clear();
        next.resize(n, NIL);
        for (i, nx) in next.iter_mut().enumerate() {
            if self.visible[i] {
                let h = Self::cell(self.pos[i], cs, size);
                *nx = head[h];
                head[h] = i as u32;
            }
        }
        cs
    }

    fn build_grid(&mut self) -> f64 {
        let (mut h, mut n) = (std::mem::take(&mut self.head), std::mem::take(&mut self.next));
        let cs = self.grid(&mut h, &mut n);
        (self.head, self.next) = (h, n);
        cs
    }

    fn cell(p: [f64; 2], cs: f64, size: usize) -> usize {
        let (cx, cy) = ((p[0] / cs).floor() as i64, (p[1] / cs).floor() as i64);
        ((cx.wrapping_mul(73856093) ^ cy.wrapping_mul(19349663)) as u64 as usize) & (size - 1)
    }

    fn cell_of(p: [f64; 2], cs: f64) -> (i64, i64) {
        ((p[0] / cs).floor() as i64, (p[1] / cs).floor() as i64)
    }

    /// Hard pairwise separation among visible nodes; frozen nodes and the dragged node are pinned obstacles.
    /// Returns whether the last pass still moved something (not converged).
    fn separate(&mut self, passes: usize) -> bool {
        let n = self.pos.len();
        let pad = self.params.padding.max(1.0);
        let mut moved = false;
        for _ in 0..passes {
            moved = false;
            let cs = self.build_grid();
            let size = self.head.len();
            let mut seen: Vec<usize> = Vec::with_capacity(9);
            for i in 0..n {
                if !self.free(i) {
                    continue;
                }
                let (cx, cy) = Self::cell_of(self.pos[i], cs);
                seen.clear();
                for dx in -1..=1i64 {
                    for dy in -1..=1i64 {
                        let h = Self::cell([((cx + dx) as f64 + 0.5) * cs, ((cy + dy) as f64 + 0.5) * cs], cs, size);
                        if seen.contains(&h) {
                            continue;
                        }
                        seen.push(h);
                        let mut jn = self.head[h];
                        while jn != NIL {
                            let j = jn as usize;
                            jn = self.next[j];
                            // Each pair once: from its lower index, or from the free side if the other is frozen.
                            if j == i || (j < i && self.free(j)) {
                                continue;
                            }
                            let (dx_, dy_) = (self.pos[j][0] - self.pos[i][0], self.pos[j][1] - self.pos[i][1]);
                            let want = self.radii[i] + self.radii[j] + pad;
                            if dx_.abs() >= want || dy_.abs() >= want {
                                continue;
                            }
                            let d = (dx_ * dx_ + dy_ * dy_).sqrt();
                            if d >= want {
                                continue;
                            }
                            let mi = self.free(i) && self.dragged != Some(i);
                            let mj = self.free(j) && self.dragged != Some(j);
                            let (wi, wj) = match (mi, mj) {
                                (true, true) => (0.5, 0.5),
                                (true, false) => (1.0, 0.0),
                                (false, true) => (0.0, 1.0),
                                _ => continue,
                            };
                            moved = true;
                            let (ux, uy) = if d < 1e-9 {
                                let a = (i * 31 + j) as f64;
                                (a.cos(), a.sin())
                            } else {
                                (dx_ / d, dy_ / d)
                            };
                            let push = want - d;
                            self.pos[i][0] -= ux * push * wi;
                            self.pos[i][1] -= uy * push * wi;
                            self.pos[j][0] += ux * push * wj;
                            self.pos[j][1] += uy * push * wj;
                        }
                    }
                }
            }
            if !moved {
                break;
            }
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_table_covers_every_param() {
        let v = serde_json::to_value(Params::default()).unwrap();
        let mut have: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        let mut table: Vec<&str> = Params::FIELDS.iter().map(|(n, _)| *n).collect();
        have.sort_unstable();
        table.sort_unstable();
        assert_eq!(have, table);
    }
}
