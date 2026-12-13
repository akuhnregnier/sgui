//! Edge bundling quality on real layouts: length ratio bundled/straight, loops, reversals, endpoints, determinism.
use serde_json::Value;
use sgui_core::bundle::{self, Bundle};
use sgui_core::*;

const STRENGTH: f64 = 0.85;

fn laid_out(file: &str) -> (Graph, Vec<[f64; 2]>) {
    let p = format!("{}/../../web/example-graphs/{file}", env!("CARGO_MANIFEST_DIR"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let g = load(&v, &Mapping::specgraph()).unwrap();
    let mut l = Layout::new(&g, Params::default());
    l.settle(2000);
    (g.clone(), l.pos.clone())
}

/// Seeded random sparse-ish graph with spatial locality (~1000 nodes).
fn random_graph(n: usize) -> (Graph, Vec<[f64; 2]>) {
    let mut s = 12345u64;
    let mut rnd = move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (s >> 33) as usize
    };
    let nodes = (0..n)
        .map(|i| Node {
            id: format!("N{i}"),
            ty: "t".into(),
            label: format!("N{i}"),
            data: Value::Null,
        })
        .collect();
    let mut edges = vec![];
    for i in 1..n {
        edges.push(Edge {
            from: rnd() % i,
            to: i,
            ty: "contains".into(),
        });
        if rnd() % 3 == 0 {
            edges.push(Edge {
                from: i,
                to: rnd() % n,
                ty: "depends_on".into(),
            });
        }
    }
    let g = Graph::new(nodes, edges);
    let mut l = Layout::new(&g, Params::default());
    l.settle(600);
    (g.clone(), l.pos.clone())
}

fn seg_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0
}

struct Stats {
    ratios: Vec<f64>,
    loops: usize,
    reversals: usize,
    bundled: usize,
}

fn measure(g: &Graph, pos: &[[f64; 2]], b: &Bundle) -> Stats {
    let mut st = Stats {
        ratios: vec![],
        loops: 0,
        reversals: 0,
        bundled: 0,
    };
    for (ei, e) in g.edges.iter().enumerate() {
        if e.from == e.to {
            continue;
        }
        let (a, z) = (pos[e.from], pos[e.to]);
        let straight = ((z[0] - a[0]).powi(2) + (z[1] - a[1]).powi(2)).sqrt();
        let path = b.path(ei);
        let curve: Vec<[f64; 2]> = if path.len() < 2 {
            vec![a, z]
        } else {
            st.bundled += 1;
            bundle::sample(path, 8)
                .iter()
                .map(|p| [p[0] as f64, p[1] as f64])
                .collect()
        };
        let len: f64 = curve
            .windows(2)
            .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
            .sum();
        st.ratios.push(len / straight.max(1e-9));
        let u = [(z[0] - a[0]) / straight, (z[1] - a[1]) / straight];
        if curve
            .windows(2)
            .any(|w| (w[1][0] - w[0][0]) * u[0] + (w[1][1] - w[0][1]) * u[1] < -1e-6)
        {
            st.reversals += 1;
        }
        let n = curve.len() - 1;
        'o: for i in 0..n {
            for j in i + 2..n {
                if seg_cross(curve[i], curve[i + 1], curve[j], curve[j + 1]) {
                    st.loops += 1;
                    break 'o;
                }
            }
        }
    }
    st.ratios.sort_by(|a, b| a.total_cmp(b));
    st
}

fn q(v: &[f64], p: f64) -> f64 {
    v[((v.len() - 1) as f64 * p) as usize]
}

fn check_graph(name: &str, g: &Graph, pos: &[[f64; 2]]) {
    let mask = vec![true; g.nodes.len()];
    let b = bundle::build(pos, &mask, &g.edges, STRENGTH);
    let st = measure(g, pos, &b);
    eprintln!(
        "{name}: edges {} bundled {} ratio p50 {:.3} p95 {:.3} max {:.3} loops {} reversals {}",
        st.ratios.len(),
        st.bundled,
        q(&st.ratios, 0.5),
        q(&st.ratios, 0.95),
        q(&st.ratios, 1.0),
        st.loops,
        st.reversals
    );
    assert!(q(&st.ratios, 0.95) <= 1.3, "{name} p95");
    assert!(q(&st.ratios, 1.0) <= 1.5, "{name} max");
    assert_eq!(st.loops, 0, "{name} loops");
    assert_eq!(st.reversals, 0, "{name} reversals");
    // endpoints preserved
    for (ei, e) in g.edges.iter().enumerate() {
        let p = b.path(ei);
        if p.len() >= 2 {
            let f = |x: [f64; 2]| [x[0] as f32, x[1] as f32];
            assert_eq!(p[0], f(pos[e.from]));
            assert_eq!(p[p.len() - 1], f(pos[e.to]));
        }
    }
    // deterministic
    let b2 = bundle::build(pos, &mask, &g.edges, STRENGTH);
    assert_eq!(b.pts, b2.pts);
    // strength 0 = straight
    let b0 = bundle::build(pos, &mask, &g.edges, 0.0);
    assert!((0..g.edges.len()).all(|i| b0.path(i).len() < 2));
}

#[test]
fn graph_03() {
    let (g, p) = laid_out("03-layered-webapp.json");
    check_graph("03", &g, &p);
}

#[test]
fn graph_08() {
    let (g, p) = laid_out("08-product-suite.json");
    check_graph("08", &g, &p);
}

#[test]
fn graph_1000() {
    let (g, p) = random_graph(1000);
    check_graph("1000", &g, &p);
}

#[test]
fn hidden_nodes_not_routed() {
    let (g, p) = laid_out("03-layered-webapp.json");
    let mut mask = vec![true; g.nodes.len()];
    mask[0] = false;
    let b = bundle::build(&p, &mask, &g.edges, STRENGTH);
    for (i, e) in g.edges.iter().enumerate() {
        if e.from == 0 || e.to == 0 {
            assert!(b.path(i).len() < 2);
        }
    }
}
