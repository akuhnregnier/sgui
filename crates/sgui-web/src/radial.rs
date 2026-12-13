//! Radial focus mode: the selected node sits in the centre, the visible nodes on concentric rings by hop
//! distance (unreached nodes on the outermost ring). Leaving the mode (or deselecting) restores the force layout.
use crate::{
    ctx::{Mode, Sim},
    fixed::{self, Fixed},
};
use std::f64::consts::{PI, TAU};

#[derive(Default)]
pub struct Radial {
    pub fx: Fixed,
    /// `(hop depth, world radius)` per non-empty ring.
    pub rings: Vec<(usize, f64)>,
}

/// Bring the layout in line with mode/selection/visibility. Called after every visible-set change.
pub fn update(s: &mut Sim) {
    let c = s
        .selected
        .filter(|_| s.mode == Mode::Radial && s.hop.len() == s.graph.nodes.len());
    let Some(c) = c else {
        if let Some(saved) = s.radial.fx.leave() {
            s.radial.rings.clear();
            fixed::finish_leave(s, saved);
        }
        return;
    };
    s.radial.fx.enter(&s.layout.pos, c);
    place(s, c);
    if s.radial.fx.rekey([c, s.depth, 0, 0]) {
        s.fit_pending = true;
    }
    s.bundle = None;
    s.bundle_job = None;
}

fn place(s: &mut Sim, c: usize) {
    let n = s.graph.nodes.len();
    let depth = s.hop.clone();
    let parent = s.hop_parent.clone();
    let vis = |i: usize| s.mask[i] && i != c;
    let maxd = (0..n)
        .filter(|&i| vis(i) && depth[i] != usize::MAX)
        .map(|i| depth[i])
        .max()
        .unwrap_or(0);
    let pad = s.layout.params.padding.max(1.0);
    let rad = &s.layout.radii;
    let rmax = rad.iter().copied().fold(0.0, f64::max);
    let gap = (s.layout.params.link_distance * 1.2)
        .max(70.0)
        .max(2.0 * rmax + pad + 8.0);
    let slot = |i: usize| 2.0 * rad[i] + pad + 6.0;
    let mut ang = vec![0.0f64; n];
    let mut pos = s.layout.pos.clone();
    pos[c] = [0.0, 0.0];
    let (mut prev, mut rings) = (0.0, vec![]);
    for d in 1..=maxd + 1 {
        let mut ring: Vec<usize> = (0..n)
            .filter(|&i| {
                vis(i)
                    && if d <= maxd {
                        depth[i] == d
                    } else {
                        depth[i] == usize::MAX
                    }
            })
            .collect();
        if ring.is_empty() {
            continue;
        }
        let key = |i: usize| -> f64 {
            if parent[i] == usize::MAX || parent[i] == c {
                0.0
            } else {
                ang[parent[i]]
            }
        };
        ring.sort_by(|&a, &b| key(a).total_cmp(&key(b)).then(a.cmp(&b)));
        let m = ring.len() as f64;
        let total: f64 = ring.iter().map(|&i| slot(i)).sum();
        let widest = ring.iter().map(|&i| slot(i)).fold(0.0, f64::max);
        let chord = if m > 1.0 { widest / (2.0 * (PI / m).sin()) } else { 0.0 };
        let r = (prev + gap).max(total / TAU * 1.05).max(chord);
        let off = key(ring[0]);
        for (j, &i) in ring.iter().enumerate() {
            let a = off + TAU * j as f64 / m;
            ang[i] = a;
            pos[i] = [r * a.cos(), r * a.sin()];
        }
        prev = r;
        if d <= maxd {
            rings.push((d, r));
        }
    }
    s.layout.pos = pos;
    s.radial.rings = rings;
    s.layout.calm();
}
