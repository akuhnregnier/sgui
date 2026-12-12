//! Force layout on top of `fjadra` (d3-force port) with collision and neighbour-coupled drag.
use crate::model::Graph;
use fjadra::{Center, Collide, Link, ManyBody, Node, SimulationBuilder};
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
        }
    }
}

pub struct Layout {
    pub params: Params,
    pub pos: Vec<[f64; 2]>,
    pub radii: Vec<f64>,
    links: Vec<(usize, usize)>,
    adj: Vec<Vec<usize>>,
    alpha: f64,
    dragged: Option<usize>,
}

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
            alpha: 1.0,
            dragged: None,
        }
    }

    pub fn alpha(&self) -> f64 {
        self.alpha
    }
    pub fn is_settled(&self) -> bool {
        self.dragged.is_none() && self.alpha < 0.002
    }
    /// Re-energise (call after parameter changes).
    pub fn reheat(&mut self) {
        self.alpha = 1.0;
        let r = self.params.node_radius;
        for (i, a) in self.adj.iter().enumerate() {
            self.radii[i] = r + 1.5 * (a.len() as f64).sqrt();
        }
    }

    fn run(&mut self, iters: usize) {
        let n = self.pos.len();
        if n == 0 {
            return;
        }
        let p = self.params.clone();
        let fixed = self.dragged;
        let nodes = self.pos.iter().enumerate().map(|(i, q)| {
            if Some(i) == fixed {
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
                Link::new(self.links.clone())
                    .distance(p.link_distance)
                    .strength(p.link_strength),
            )
            .add_force("charge", ManyBody::new().strength(p.charge))
            .add_force("center", Center::new().strength(p.center_strength));
        if p.collide {
            let radii: Vec<f64> = self.radii.iter().map(|r| r + p.padding / 2.0).collect();
            sim = sim.add_force("collide", Collide::new().radius(move |i| radii[i]).iterations(3));
        }
        if let Some(d) = fixed {
            let pairs: Vec<_> = self.adj[d].iter().map(|&j| (d, j)).collect();
            sim = sim.add_force(
                "drag",
                Link::new(pairs).distance(p.drag_distance).strength(p.drag_coupling),
            );
        }
        sim.tick(iters);
        for (dst, src) in self.pos.iter_mut().zip(sim.positions()) {
            *dst = src;
        }
        for _ in 0..iters {
            self.alpha += (0.0 - self.alpha) * p.alpha_decay;
        }
        if p.collide {
            self.separate(30);
        }
    }

    /// One animation step (cheap enough for per-frame use). While dragging, alpha is kept warm.
    pub fn tick(&mut self) {
        if self.dragged.is_some() {
            self.alpha = self.alpha.max(0.3);
        }
        if !self.is_settled() {
            self.run(1);
        }
    }

    /// Run until settled (or `max_iters`), then guarantee no overlap.
    pub fn settle(&mut self, max_iters: usize) {
        self.dragged = None;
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
        }
    }
    pub fn drag_to(&mut self, i: usize, x: f64, y: f64) {
        if i < self.pos.len() {
            self.dragged = Some(i);
            self.pos[i] = [x, y];
        }
    }
    pub fn drag_end(&mut self) {
        self.dragged = None;
    }
    pub fn dragged(&self) -> Option<usize> {
        self.dragged
    }

    /// Number of node pairs closer than the sum of their radii.
    pub fn overlaps(&self) -> usize {
        let mut c = 0;
        for i in 0..self.pos.len() {
            for j in i + 1..self.pos.len() {
                if self.dist(i, j) < self.radii[i] + self.radii[j] - 0.5 {
                    c += 1;
                }
            }
        }
        c
    }

    fn dist(&self, i: usize, j: usize) -> f64 {
        let (a, b) = (self.pos[i], self.pos[j]);
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
    }

    /// Hard pairwise separation; the dragged node is pinned.
    fn separate(&mut self, passes: usize) {
        let n = self.pos.len();
        let pad = self.params.padding.max(1.0);
        for _ in 0..passes {
            let mut moved = false;
            for i in 0..n {
                for j in i + 1..n {
                    let want = self.radii[i] + self.radii[j] + pad;
                    let (dx, dy) = (self.pos[j][0] - self.pos[i][0], self.pos[j][1] - self.pos[i][1]);
                    let d = (dx * dx + dy * dy).sqrt();
                    if d >= want {
                        continue;
                    }
                    moved = true;
                    let (ux, uy) = if d < 1e-9 {
                        let a = (i * 31 + j) as f64;
                        (a.cos(), a.sin())
                    } else {
                        (dx / d, dy / d)
                    };
                    let push = want - d;
                    let (wi, wj) = match self.dragged {
                        Some(k) if k == i => (0.0, 1.0),
                        Some(k) if k == j => (1.0, 0.0),
                        _ => (0.5, 0.5),
                    };
                    self.pos[i][0] -= ux * push * wi;
                    self.pos[i][1] -= uy * push * wi;
                    self.pos[j][0] += ux * push * wj;
                    self.pos[j][1] += uy * push * wj;
                }
            }
            if !moved {
                break;
            }
        }
    }
}
