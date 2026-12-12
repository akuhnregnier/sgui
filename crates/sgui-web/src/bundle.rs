//! Hierarchical edge bundling (Holten) over a spatial hierarchy: visible nodes are recursively split by a
//! median kd-tree; an edge is routed leaf -> ancestors -> lowest common ancestor -> ancestors -> leaf through
//! the cluster centroids, then straightened by `beta`. Edges that share a route segment visually bundle.
//! The result is cached (world coordinates) and only rebuilt after the layout settles or the visible set
//! changes, never per frame.
use sgui_core::Edge;

pub struct Bundle {
    /// Control points of all edges, back to back; edge `i` owns `pts[start[i]..start[i + 1]]` (empty = not bundled).
    pub pts: Vec<[f32; 2]>,
    pub start: Vec<u32>,
    /// World bounding box `[x0, y0, x1, y1]` of every edge's control points.
    pub bbox: Vec<[f32; 4]>,
}

impl Bundle {
    pub fn path(&self, ei: usize) -> &[[f32; 2]] {
        &self.pts[self.start[ei] as usize..self.start[ei + 1] as usize]
    }
}

struct Tn {
    parent: u32,
    depth: u32,
    cent: [f64; 2],
}

const LEAF: usize = 3;
const NIL: u32 = u32::MAX;

/// Build the kd hierarchy over `ids`; returns tree nodes and the leaf of every graph node.
fn tree(pos: &[[f64; 2]], ids: &mut [usize], leaf_of: &mut [u32]) -> Vec<Tn> {
    let mut t: Vec<Tn> = vec![];
    let mut stack: Vec<(usize, usize, u32)> = vec![(0, ids.len(), NIL)];
    while let Some((a, b, parent)) = stack.pop() {
        let slice = &mut ids[a..b];
        let cent = {
            let (sx, sy) = slice
                .iter()
                .fold((0.0, 0.0), |(x, y), &i| (x + pos[i][0], y + pos[i][1]));
            [sx / slice.len() as f64, sy / slice.len() as f64]
        };
        let me = t.len() as u32;
        let depth = if parent == NIL { 0 } else { t[parent as usize].depth + 1 };
        t.push(Tn { parent, depth, cent });
        if slice.len() <= LEAF {
            for &i in slice.iter() {
                leaf_of[i] = me;
            }
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for &i in slice.iter() {
            x0 = x0.min(pos[i][0]);
            x1 = x1.max(pos[i][0]);
            y0 = y0.min(pos[i][1]);
            y1 = y1.max(pos[i][1]);
        }
        let axis = usize::from(y1 - y0 > x1 - x0);
        let mid = slice.len() / 2;
        slice.select_nth_unstable_by(mid, |&p, &q| pos[p][axis].total_cmp(&pos[q][axis]));
        stack.push((a, a + mid, me));
        stack.push((a + mid, b, me));
    }
    t
}

/// Route every edge whose ends are both visible. `beta` in 0..=1 = bundling strength.
pub fn build(pos: &[[f64; 2]], mask: &[bool], edges: &[Edge], beta: f64) -> Bundle {
    let mut ids: Vec<usize> = (0..pos.len()).filter(|&i| mask[i]).collect();
    let mut leaf_of = vec![NIL; pos.len()];
    let t = if ids.is_empty() {
        vec![]
    } else {
        tree(pos, &mut ids, &mut leaf_of)
    };
    let mut b = Bundle {
        pts: Vec::with_capacity(edges.len() * 6),
        start: Vec::with_capacity(edges.len() + 1),
        bbox: Vec::with_capacity(edges.len()),
    };
    let mut route: Vec<[f64; 2]> = vec![];
    let mut down: Vec<[f64; 2]> = vec![];
    for e in edges {
        b.start.push(b.pts.len() as u32);
        if e.from == e.to || leaf_of[e.from] == NIL || leaf_of[e.to] == NIL {
            b.bbox.push([0.0; 4]);
            continue;
        }
        let (mut x, mut y) = (leaf_of[e.from], leaf_of[e.to]);
        route.clear();
        down.clear();
        route.push(pos[e.from]);
        while x != y {
            let (dx, dy) = (t[x as usize].depth, t[y as usize].depth);
            if dx >= dy {
                x = t[x as usize].parent;
                route.push(t[x as usize].cent);
            }
            if dy >= dx && x != y {
                y = t[y as usize].parent;
                down.push(t[y as usize].cent);
            }
        }
        // `x == y` is the LCA, already on the route via the last climb of one side; avoid the duplicate.
        if let (Some(a), Some(c)) = (route.last(), down.last()) {
            if a == c {
                down.pop();
            }
        }
        route.extend(down.iter().rev());
        route.push(pos[e.to]);
        let n = route.len();
        let (p0, pn) = (route[0], route[n - 1]);
        let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (i, p) in route.iter().enumerate() {
            let f = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
            let q = [
                (beta * p[0] + (1.0 - beta) * (p0[0] + f * (pn[0] - p0[0]))) as f32,
                (beta * p[1] + (1.0 - beta) * (p0[1] + f * (pn[1] - p0[1]))) as f32,
            ];
            bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[0]), bb[3].max(q[1])];
            b.pts.push(q);
        }
        b.bbox.push(bb);
    }
    b.start.push(b.pts.len() as u32);
    b
}
