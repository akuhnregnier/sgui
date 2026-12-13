//! Force-directed edge bundling (Holten & van Wijk) with edge compatibility, constrained for readability.
//!
//! Every edge is a straight segment with a few subdivision points that may only move sideways (along the
//! edge normal), so each route is a graph over the edge axis: no loops, no direction reversals, endpoints
//! fixed. Only compatible edges (angle, scale, position, visibility) attract each other. Offsets are bounded
//! relative to the edge length (sine envelope) and a final per-edge length cap shrinks any route longer than
//! `MAX_RATIO` x straight. The computation is a resumable job (`Bundler::step`) so the caller can time-slice it.
use crate::model::Edge;

pub struct Bundle {
    /// Control points of all edges, back to back; edge `i` owns `pts[start[i]..start[i + 1]]` (empty = straight).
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

/// Interior subdivision points per cycle, and iterations per cycle.
const CYCLES: [(usize, usize); 3] = [(1, 24), (3, 16), (7, 10)];
/// Compatible partners kept per edge, candidates scanned per edge, minimum total compatibility.
const PARTNERS: usize = 12;
const SCAN: usize = 300;
const MIN_COMPAT: f64 = 0.6;
/// Per-edge route length cap relative to straight (control polygon).
const MAX_RATIO: f64 = 1.2;
/// Max sideways offset of an interior point relative to edge length at strength 1.
const MAX_OFFSET: f64 = 0.25;
const STEP: f64 = 0.4;
const SMOOTH: f64 = 0.25;

#[derive(Clone, Copy, Default)]
struct Seg {
    a: [f64; 2],
    u: [f64; 2],
    n: [f64; 2],
    len: f64,
    mid: [f64; 2],
    on: bool,
}

#[derive(PartialEq)]
enum Phase {
    Partners,
    Relax,
    Done,
}

pub struct Bundler {
    segs: Vec<Seg>,
    ends: Vec<([f64; 2], [f64; 2])>,
    partners: Vec<Vec<(u32, f32)>>,
    strength: f64,
    phase: Phase,
    cursor: usize,
    cycle: usize,
    iter: usize,
    /// Current offsets, `m` per edge, and the next-iteration buffer.
    off: Vec<f32>,
    next: Vec<f32>,
    m: usize,
    grid: Option<Grid>,
}

struct Grid {
    cell: f64,
    cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
}

fn compat(p: &Seg, q: &Seg) -> f64 {
    let ca = (p.u[0] * q.u[0] + p.u[1] * q.u[1]).abs();
    if ca < 0.5 {
        return 0.0;
    }
    let lavg = (p.len + q.len) / 2.0;
    let cs = 2.0 / (lavg / p.len.min(q.len) + p.len.max(q.len) / lavg);
    let d = ((p.mid[0] - q.mid[0]).powi(2) + (p.mid[1] - q.mid[1]).powi(2)).sqrt();
    let cp = lavg / (lavg + d);
    let c = ca * cs * cp;
    if c < MIN_COMPAT {
        return 0.0;
    }
    c * vis(p, q).min(vis(q, p))
}

/// Visibility of `q` from `p`: how much of `q` projects onto `p`'s span, centred.
fn vis(p: &Seg, q: &Seg) -> f64 {
    let proj = |x: [f64; 2]| (x[0] - p.a[0]) * p.u[0] + (x[1] - p.a[1]) * p.u[1];
    let qb = [q.a[0] + q.u[0] * q.len, q.a[1] + q.u[1] * q.len];
    let (i0, i1) = (proj(q.a), proj(qb));
    let im = (i0 + i1) / 2.0;
    let w = (i1 - i0).abs().max(1e-9);
    (1.0 - 2.0 * (p.len / 2.0 - im).abs() / w).max(0.0)
}

impl Bundler {
    /// Prepare bundling of all edges whose ends are both visible. `strength` 0..=1 (0 = straight).
    pub fn new(pos: &[[f64; 2]], mask: &[bool], edges: &[Edge], strength: f64) -> Self {
        let strength = strength.clamp(0.0, 1.0);
        let mut ends = Vec::with_capacity(edges.len());
        let segs: Vec<Seg> = edges
            .iter()
            .map(|e| {
                ends.push((pos[e.from], pos[e.to]));
                let (a, b) = (pos[e.from], pos[e.to]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dy * dy).sqrt();
                if e.from == e.to || !mask[e.from] || !mask[e.to] || len < 1.0 || strength <= 0.0 {
                    return Seg::default();
                }
                let u = [dx / len, dy / len];
                Seg {
                    a,
                    u,
                    n: [-u[1], u[0]],
                    len,
                    mid: [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
                    on: true,
                }
            })
            .collect();
        let (m0, _) = CYCLES[0];
        let n = segs.len();
        let mut job = Bundler {
            segs,
            ends,
            partners: vec![vec![]; n],
            strength,
            phase: Phase::Partners,
            cursor: 0,
            cycle: 0,
            iter: 0,
            off: vec![0.0; n * m0],
            next: vec![0.0; n * m0],
            m: m0,
            grid: None,
        };
        let on: Vec<&Seg> = job.segs.iter().filter(|s| s.on).collect();
        if on.is_empty() {
            job.phase = Phase::Done;
        } else {
            let mean = on.iter().map(|s| s.len).sum::<f64>() / on.len() as f64;
            let cell = mean.max(10.0);
            let mut cells: std::collections::HashMap<(i32, i32), Vec<u32>> = Default::default();
            for (i, s) in job.segs.iter().enumerate().filter(|(_, s)| s.on) {
                cells.entry(cell_of(s.mid, cell)).or_default().push(i as u32);
            }
            job.grid = Some(Grid { cell, cells });
        }
        job
    }

    pub fn is_done(&self) -> bool {
        self.phase == Phase::Done
    }

    /// Do about `work` edge-units of work (an edge costs one unit per phase step). Returns true when finished.
    pub fn step(&mut self, work: usize) -> bool {
        let n = self.segs.len();
        let mut left = work.max(1);
        while left > 0 && self.phase != Phase::Done {
            let end = (self.cursor + left).min(n);
            let did = end - self.cursor;
            match self.phase {
                Phase::Partners => {
                    for i in self.cursor..end {
                        self.find_partners(i);
                    }
                }
                Phase::Relax => {
                    for i in self.cursor..end {
                        self.relax(i);
                    }
                }
                Phase::Done => {}
            }
            left = left.saturating_sub(did.max(1));
            self.cursor = end;
            if self.cursor < n {
                continue;
            }
            self.cursor = 0;
            match self.phase {
                Phase::Partners => self.phase = Phase::Relax,
                Phase::Relax => {
                    std::mem::swap(&mut self.off, &mut self.next);
                    self.iter += 1;
                    if self.iter >= CYCLES[self.cycle].1 {
                        self.iter = 0;
                        self.cycle += 1;
                        if self.cycle >= CYCLES.len() {
                            self.phase = Phase::Done;
                        } else {
                            self.refine(CYCLES[self.cycle].0);
                        }
                    }
                }
                Phase::Done => {}
            }
        }
        self.phase == Phase::Done
    }

    fn find_partners(&mut self, i: usize) {
        let s = self.segs[i];
        if !s.on {
            return;
        }
        let g = self.grid.as_ref().unwrap();
        let r = ((1.2 * s.len / g.cell).ceil() as i32).clamp(1, 3);
        let (cx, cy) = cell_of(s.mid, g.cell);
        let mut cand: Vec<(u32, f32)> = vec![];
        let mut scanned = 0;
        'o: for dy in -r..=r {
            for dx in -r..=r {
                let Some(v) = g.cells.get(&(cx + dx, cy + dy)) else {
                    continue;
                };
                for &j in v {
                    if j as usize == i {
                        continue;
                    }
                    scanned += 1;
                    let c = compat(&s, &self.segs[j as usize]);
                    if c > 0.0 {
                        cand.push((j, c as f32));
                    }
                    if scanned >= SCAN {
                        break 'o;
                    }
                }
            }
        }
        cand.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        cand.truncate(PARTNERS);
        self.partners[i] = cand;
    }

    /// World position of point `k` (of `m`) of edge `i` with sideways offset `o`.
    fn point(&self, i: usize, k: usize, o: f32) -> [f64; 2] {
        let s = &self.segs[i];
        let t = (k + 1) as f64 / (self.m + 1) as f64;
        let (d, o) = (s.len * t, o as f64);
        [s.a[0] + s.u[0] * d + s.n[0] * o, s.a[1] + s.u[1] * d + s.n[1] * o]
    }

    fn relax(&mut self, i: usize) {
        let m = self.m;
        let s = self.segs[i];
        if !s.on {
            return;
        }
        let cap = MAX_OFFSET * self.strength;
        for k in 0..m {
            let o = self.off[i * m + k];
            let p = self.point(i, k, o);
            let (mut sw, mut sd) = (0.0f64, 0.0f64);
            for &(j, c) in &self.partners[i] {
                let j = j as usize;
                let rev = s.u[0] * self.segs[j].u[0] + s.u[1] * self.segs[j].u[1] < 0.0;
                let kj = if rev { m - 1 - k } else { k };
                let q = self.point(j, kj, self.off[j * m + kj]);
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let side = dx * s.n[0] + dy * s.n[1];
                let dist = (dx * dx + dy * dy).sqrt();
                let w = c as f64 / (1.0 + (dist / (0.3 * s.len)).powi(2));
                sw += w;
                sd += w * side;
            }
            let prev = if k == 0 { 0.0 } else { self.off[i * m + k - 1] as f64 };
            let nxt = if k + 1 == m {
                0.0
            } else {
                self.off[i * m + k + 1] as f64
            };
            let mut v = o as f64 + STEP * sd / (1.0 + sw);
            v = (1.0 - SMOOTH) * v + SMOOTH * (prev + nxt) / 2.0;
            let t = (k + 1) as f64 / (m + 1) as f64;
            let lim = cap * s.len * (std::f64::consts::PI * t).sin();
            self.next[i * m + k] = v.clamp(-lim, lim) as f32;
        }
    }

    /// Double the subdivision: new offsets by linear interpolation of the old ones.
    fn refine(&mut self, m2: usize) {
        let (m, n) = (self.m, self.segs.len());
        let mut out = vec![0.0f32; n * m2];
        for i in 0..n {
            for k in 0..m2 {
                let t = (k + 1) as f64 / (m2 + 1) as f64 * (m + 1) as f64 - 1.0;
                let (a, b) = (t.floor() as i64, t.floor() as i64 + 1);
                let at = |x: i64| {
                    if x < 0 || x >= m as i64 {
                        0.0
                    } else {
                        self.off[i * m + x as usize] as f64
                    }
                };
                let f = t - a as f64;
                out[i * m2 + k] = ((1.0 - f) * at(a) + f * at(b)) as f32;
            }
        }
        self.next = vec![0.0; n * m2];
        self.off = out;
        self.m = m2;
    }

    /// Final routes (valid when `is_done`; otherwise straight for unfinished edges is NOT guaranteed, call after done).
    pub fn finish(&self) -> Bundle {
        let m = self.m;
        let n = self.segs.len();
        let mut b = Bundle {
            pts: Vec::with_capacity(n * (m + 2)),
            start: Vec::with_capacity(n + 1),
            bbox: Vec::with_capacity(n),
        };
        let mut route: Vec<[f64; 2]> = vec![];
        for i in 0..n {
            b.start.push(b.pts.len() as u32);
            let s = &self.segs[i];
            let offs = &self.off[i * m..(i + 1) * m];
            if !s.on || offs.iter().all(|o| o.abs() < 0.25) {
                b.bbox.push([0.0; 4]);
                continue;
            }
            let build = |f: f64, route: &mut Vec<[f64; 2]>| {
                route.clear();
                route.push(self.ends[i].0);
                for (k, &o) in offs.iter().enumerate() {
                    route.push(self.point(i, k, (o as f64 * f) as f32));
                }
                route.push(self.ends[i].1);
            };
            let poly = |r: &[[f64; 2]]| -> f64 {
                r.windows(2)
                    .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
                    .sum()
            };
            build(1.0, &mut route);
            if poly(&route) > MAX_RATIO * s.len {
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..10 {
                    let f = (lo + hi) / 2.0;
                    build(f, &mut route);
                    if poly(&route) > MAX_RATIO * s.len {
                        hi = f;
                    } else {
                        lo = f;
                    }
                }
                build(lo, &mut route);
            }
            let mut bb = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for p in &route {
                let q = [p[0] as f32, p[1] as f32];
                bb = [bb[0].min(q[0]), bb[1].min(q[1]), bb[2].max(q[0]), bb[3].max(q[1])];
                b.pts.push(q);
            }
            b.bbox.push(bb);
        }
        b.start.push(b.pts.len() as u32);
        b
    }
}

fn cell_of(p: [f64; 2], cell: f64) -> (i32, i32) {
    ((p[0] / cell).floor() as i32, (p[1] / cell).floor() as i32)
}

/// Run the whole computation synchronously (tests, tools).
pub fn build(pos: &[[f64; 2]], mask: &[bool], edges: &[Edge], strength: f64) -> Bundle {
    let mut j = Bundler::new(pos, mask, edges, strength);
    while !j.step(usize::MAX / 4) {}
    j.finish()
}

/// Cubic Bezier controls `(c1, c2)` for the segment `p1 -> p2` of a Catmull-Rom spline through the route
/// (`p0`/`p3` = neighbours; at the route ends pass the end point itself, so the end tangent follows the last leg).
pub fn cr_controls(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    (
        [p1[0] + (p2[0] - p0[0]) / 6.0, p1[1] + (p2[1] - p0[1]) / 6.0],
        [p2[0] - (p3[0] - p1[0]) / 6.0, p2[1] - (p3[1] - p1[1]) / 6.0],
    )
}

/// Flatten the spline the renderer draws (`per` samples per segment).
pub fn sample(pts: &[[f32; 2]], per: usize) -> Vec<[f32; 2]> {
    let m = pts.len();
    let mut out = vec![pts[0]];
    for i in 0..m - 1 {
        let (p1, p2) = (pts[i], pts[i + 1]);
        let (c1, c2) = cr_controls(pts[i.saturating_sub(1)], p1, p2, pts[(i + 2).min(m - 1)]);
        for s in 1..=per {
            let t = s as f32 / per as f32;
            let a = 1.0 - t;
            let (w0, w1, w2, w3) = (a * a * a, 3.0 * a * a * t, 3.0 * a * t * t, t * t * t);
            out.push([
                w0 * p1[0] + w1 * c1[0] + w2 * c2[0] + w3 * p2[0],
                w0 * p1[1] + w1 * c1[1] + w2 * c2[1] + w3 * p2[1],
            ]);
        }
    }
    out
}
