//! Hierarchical focus mode: the selected node on the middle row, its ancestors on rows above (one row per hop),
//! its descendants on rows below, optionally its siblings (other children of its direct parents) on its own row.
//! Ancestors/descendants follow the default bottom-bar edge types. The layout is fixed and deterministic;
//! leaving the mode (or deselecting) restores the force layout.
use crate::{
    ctx::{label_width, Mode, Sim},
    fixed::{self, Fixed},
    graphops,
};

#[derive(Default)]
pub struct Hier {
    pub fx: Fixed,
    /// Rows `(level, world y)`: negative = ancestors (above), 0 = selection (+ siblings), positive = descendants.
    pub rows: Vec<(i32, f64)>,
    /// `(level, nodes)` of the current selection, computed by `recompute` (the visible set follows it).
    pub plan: Vec<(i32, Vec<usize>)>,
    pub up: usize,
    pub down: usize,
    pub siblings: bool,
}

impl Hier {
    /// Default rows above / below the selection (also the initial value of the UI signals).
    pub const DEFAULT_ROWS: usize = 3;
    /// Slider step meaning "no limit" (rows bounded only by the graph); 0 = no rows in that direction.
    pub const ALL: usize = 11;
    pub fn new() -> Self {
        Hier {
            up: Self::DEFAULT_ROWS,
            down: Self::DEFAULT_ROWS,
            ..Default::default()
        }
    }
}

/// Visible set of hierarchical mode for selection `c`: exactly the planned rows (stores the plan in `s.hier`).
pub fn visible(s: &mut Sim, c: usize, base: &[bool]) -> Vec<bool> {
    s.hier.plan = plan(s, c, base);
    let mut mask = vec![false; base.len()];
    for &i in s.hier.plan.iter().flat_map(|r| &r.1) {
        mask[i] = true;
    }
    mask
}

/// Rows for selection `c`, restricted to nodes in `base`; deterministic (hop then label).
pub fn plan(s: &Sim, c: usize, base: &[bool]) -> Vec<(i32, Vec<usize>)> {
    let g = &s.graph;
    let types = graphops::default_sandwich_types(g, &s.mapping);
    let within = |v: Vec<(usize, usize)>, max: usize| -> Vec<(usize, usize)> {
        v.into_iter()
            .filter(|&(i, d)| (max >= Hier::ALL || d <= max) && base[i])
            .collect()
    };
    let all_anc = graphops::closure(g, c, &types, false);
    let anc = within(all_anc.clone(), s.hier.up);
    let desc = within(graphops::closure(g, c, &types, true), s.hier.down);
    let mut placed = vec![false; g.nodes.len()];
    placed[c] = true;
    let mut rows: Vec<(i32, Vec<usize>)> = vec![];
    let mut push = |level: i32, i: usize, rows: &mut Vec<(i32, Vec<usize>)>| {
        if placed[i] {
            return;
        }
        placed[i] = true;
        match rows.iter_mut().find(|r| r.0 == level) {
            Some(r) => r.1.push(i),
            None => rows.push((level, vec![i])),
        }
    };
    for &(i, d) in &anc {
        push(-(d as i32), i, &mut rows);
    }
    for &(i, d) in &desc {
        push(d as i32, i, &mut rows);
    }
    if s.hier.siblings {
        let mut kids: Vec<Vec<usize>> = vec![vec![]; g.nodes.len()];
        for e in g.edges.iter().filter(|e| types.contains(&e.ty)) {
            kids[e.from].push(e.to);
        }
        // Direct parents count even when no ancestor rows are shown.
        let mut sib: Vec<usize> = within(all_anc, Hier::ALL)
            .iter()
            .filter(|&&(_, d)| d == 1)
            .flat_map(|&(p, _)| kids[p].iter().copied())
            .filter(|&i| base[i])
            .collect();
        sib.sort_by(|&a, &b| g.nodes[a].label.cmp(&g.nodes[b].label).then(a.cmp(&b)));
        for i in sib {
            push(0, i, &mut rows);
        }
    }
    rows.push((0, vec![c]));
    rows.sort_by_key(|r| r.0);
    rows
}

/// Bring the layout in line with mode/selection/visibility. Called after every visible-set change.
pub fn update(s: &mut Sim) {
    let c = s
        .selected
        .filter(|_| s.mode == Mode::Hierarchical && !s.hier.plan.is_empty());
    let Some(c) = c else {
        if let Some(saved) = s.hier.fx.leave() {
            s.hier.rows.clear();
            fixed::finish_leave(s, saved);
        }
        return;
    };
    s.hier.fx.enter(&s.layout.pos, c);
    place(s, c);
    if s.hier
        .fx
        .rekey([c, s.hier.up, s.hier.down, usize::from(s.hier.siblings)])
    {
        s.fit_pending = true;
    }
    s.bundle = None;
    s.bundle_job = None;
}

fn place(s: &mut Sim, c: usize) {
    let pad = s.layout.params.padding.max(1.0);
    let rad = &s.layout.radii;
    let rmax = rad.iter().copied().fold(0.0, f64::max);
    let gap = (s.layout.params.link_distance * 1.2)
        .max(70.0)
        .max(2.0 * rmax + pad + 8.0);
    let slot = |i: usize| (2.0 * rad[i] + pad + 6.0).max(label_width(&s.graph.nodes[i].label) * 0.5);
    let mut pos = s.layout.pos.clone();
    let mut rows = vec![];
    for (level, nodes) in &s.hier.plan {
        let y = *level as f64 * gap;
        // The selection sits in the middle of its row, siblings split to both sides.
        let order: Vec<usize> = if *level == 0 {
            let sib: Vec<usize> = nodes.iter().copied().filter(|&i| i != c).collect();
            let half = sib.len().div_ceil(2);
            sib[..half]
                .iter()
                .copied()
                .chain([c])
                .chain(sib[half..].iter().copied())
                .collect()
        } else {
            nodes.clone()
        };
        let total: f64 = order.iter().map(|&i| slot(i)).sum();
        let mut x = -total / 2.0;
        for &i in &order {
            pos[i] = [x + slot(i) / 2.0, y];
            x += slot(i);
        }
        if *level == 0 {
            // Keep the selection exactly at the origin (shift the row).
            let dx = pos[c][0];
            for &i in &order {
                pos[i][0] -= dx;
            }
        }
        rows.push((*level, y));
    }
    s.layout.pos = pos;
    s.hier.rows = rows;
    s.layout.calm();
}
