//! Natural-language filter eval against a real model. `#[ignore]`d and gated on `SGUI_LLM_EVAL=1`.
//!
//! Needs a running `sgui serve` whose `[llm]` config points at the model under test:
//!   SGUI_CONFIG_HOME=/tmp/x ./target/debug/sgui serve --addr 127.0.0.1:18790
//!   SGUI_LLM_EVAL=1 cargo test -p sgui-core --test nl_eval -- --ignored --nocapture
//! Env: SGUI_EVAL_URL (default http://127.0.0.1:18790), SGUI_EVAL_FILTER (substring of the query or
//! graph), SGUI_EVAL_LIMIT (max scenarios), SGUI_EVAL_MIN (min with-repair pass rate, default 0.9;
//! 0 = report only), SGUI_EVAL_BUDGET_SECS (stop starting scenarios after this long).
//!
//! Each scenario has an EXPECTED node-id set computed by an independent reference (plain graph
//! traversal below, not the DSL evaluator) or by constructing the DSL directly. Score = the resolved
//! filter's matched set equals the expected set.
use serde_json::{json, Value};
use sgui_core::nl_filter::{matched_ids, resolve, Msg, Role};
use sgui_core::*;
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

type Set = BTreeSet<String>;

fn load_example(name: &str) -> Graph {
    let p = format!("{}/../../web/example-graphs/{name}.json", env!("CARGO_MANIFEST_DIR"));
    load(
        &serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap(),
        &Mapping::specgraph(),
    )
    .unwrap()
}

// ---- independent reference implementations -------------------------------------------------

fn of_types(g: &Graph, types: &[&str]) -> Set {
    g.nodes
        .iter()
        .filter(|n| types.contains(&n.ty.as_str()))
        .map(|n| n.id.clone())
        .collect()
}
fn all(g: &Graph) -> Set {
    g.nodes.iter().map(|n| n.id.clone()).collect()
}
fn minus(a: &Set, b: &Set) -> Set {
    a.difference(b).cloned().collect()
}
fn inter(a: &Set, b: &Set) -> Set {
    a.intersection(b).cloned().collect()
}
fn union(a: &Set, b: &Set) -> Set {
    a.union(b).cloned().collect()
}
/// Nodes reachable from `id` along `edge` (forward = source->target), up to `depth` hops; includes `id`.
fn reach(g: &Graph, id: &str, edge: &str, forward: bool, depth: usize) -> Set {
    let mut seen: Set = [id.to_string()].into();
    let mut frontier = seen.clone();
    for _ in 0..depth {
        let mut next = Set::new();
        for e in g.edges.iter().filter(|e| e.ty == edge) {
            let (a, b) = (&g.nodes[e.from].id, &g.nodes[e.to].id);
            let (s, t) = if forward { (a, b) } else { (b, a) };
            if frontier.contains(s) && !seen.contains(t) {
                next.insert(t.clone());
            }
        }
        seen.extend(next.iter().cloned());
        frontier = next;
    }
    seen
}
fn without(mut s: Set, id: &str) -> Set {
    s.remove(id);
    s
}
fn within(g: &Graph, id: &str, depth: usize) -> Set {
    let mut seen: Set = [id.to_string()].into();
    for _ in 0..depth {
        let cur = seen.clone();
        for e in &g.edges {
            let (a, b) = (&g.nodes[e.from].id, &g.nodes[e.to].id);
            if cur.contains(a) {
                seen.insert(b.clone());
            }
            if cur.contains(b) {
                seen.insert(a.clone());
            }
        }
    }
    seen
}
fn inside(g: &Graph, id: &str) -> Set {
    reach(g, id, "contains", true, 99)
}
fn with_edge(g: &Graph, edge: &str) -> Set {
    g.edges
        .iter()
        .filter(|e| e.ty == edge)
        .flat_map(|e| [g.nodes[e.from].id.clone(), g.nodes[e.to].id.clone()])
        .collect()
}
/// Nodes `id` constrains. The library applies upstream's effective-constraint rules incl. layer
/// propagation (verified against the spec'd parity tests), so use it instead of re-deriving them.
fn constrained_by(g: &Graph, id: &str) -> Set {
    dsl(g, json!({"op":"constrained_by","id":id}))
}
fn constrained_by_any(g: &Graph, ids: &Set) -> Set {
    ids.iter().flat_map(|i| constrained_by(g, i)).collect()
}
fn dsl(g: &Graph, f: Value) -> Set {
    matched_ids(g, &serde_json::from_value(f).unwrap())
        .into_iter()
        .collect()
}
fn text(g: &Graph, w: &str) -> Set {
    g.nodes
        .iter()
        .filter(|n| search_text(n, w))
        .map(|n| n.id.clone())
        .collect()
}

struct Sc {
    graph: &'static str,
    query: &'static str,
    expect: fn(&Graph) -> Set,
}

const G3: &str = "03-layered-webapp";
const G4: &str = "04-decision-heavy";
const G8: &str = "08-product-suite";

fn scenarios() -> Vec<Sc> {
    macro_rules! s {
        ($g:expr, $q:expr, $e:expr) => {
            Sc {
                graph: $g,
                query: $q,
                expect: $e,
            }
        };
    }
    vec![
        // graph 03: layered web app
        s!(G3, "show me all the policies", |g| of_types(g, &["policy"])),
        s!(G3, "only decisions and foundations please", |g| of_types(
            g,
            &["decision", "foundation"]
        )),
        s!(G3, "hide the behaviors, show everything else", |g| minus(
            &all(g),
            &of_types(g, &["behavior"])
        )),
        s!(
            G3,
            "Log In and everything it depends on, directly or transitively",
            |g| reach(g, "ACCOUNTS-02", "depends_on", true, 99)
        ),
        s!(
            G3,
            "what depends on Register Cook, directly or indirectly? do not include Register Cook itself",
            |g| without(reach(g, "ACCOUNTS-01", "depends_on", false, 99), "ACCOUNTS-01")
        ),
        s!(G3, "the Shopping Lists feature and everything it contains", |g| inside(
            g, "SHOPPING"
        )),
        s!(G3, "everything within one hop of Edit Profile", |g| within(
            g,
            "ACCOUNTS-03",
            1
        )),
        s!(G3, "policies and the behaviours they constrain", |g| {
            let pol = of_types(g, &["policy"]);
            union(&pol, &inter(&of_types(g, &["behavior"]), &constrained_by_any(g, &pol)))
        }),
        s!(G3, "which nodes have no constraints at all?", |g| dsl(
            g,
            json!({"op":"not","arg":{"op":"has_constraints"}})
        )),
        s!(G3, "features that are subject to some constraint", |g| inter(
            &of_types(g, &["feature"]),
            &dsl(g, json!({"op":"has_constraints"}))
        )),
        s!(G3, "show every path between Register Cook and Scale Servings", |g| dsl(
            g,
            json!({"op":"path","from":"ACCOUNTS-01","to":"RECIPES-03"})
        )),
        s!(G3, "anything that mentions import", |g| text(g, "import")),
        s!(G3, "nodes that take part in verified_by links", |g| with_edge(
            g,
            "verified_by"
        )),
        s!(G3, "what is constrained by Security Headers Baseline?", |g| {
            constrained_by(g, "POL-SEC-01")
        }),
        s!(G3, "behaviors that belong to the Accounts feature", |g| inter(
            &of_types(g, &["behavior"]),
            &inside(g, "ACCOUNTS")
        )),
        s!(
            G3,
            "everything that relies on Core Platform, transitively, excluding Core Platform itself",
            |g| without(reach(g, "PLATFORM", "depends_on", false, 99), "PLATFORM")
        ),
        s!(G3, "design tokens and API contracts", |g| of_types(
            g,
            &["design_token", "api_contract"]
        )),
        // graph 04: decision heavy
        s!(G4, "nodes involved in supersedes relationships", |g| with_edge(
            g,
            "supersedes"
        )),
        s!(G4, "Trial Balance plus everything it needs, transitively", |g| reach(
            g,
            "REPORTING-01",
            "depends_on",
            true,
            99
        )),
        s!(G4, "what does Immutable Audit Log constrain?", |g| constrained_by(
            g,
            "DEC-AUD-01"
        )),
        s!(G4, "policies that have any constraint at all", |g| inter(
            &of_types(g, &["policy"]),
            &dsl(g, json!({"op":"has_constraints"}))
        )),
        s!(G4, "everything within 2 hops of Ledger Account", |g| within(
            g,
            "DOM-ACCT-01",
            2
        )),
        s!(
            G4,
            "only the nodes that directly depend on Kafka As Event Broker, not Kafka itself",
            |g| without(reach(g, "DEC-EVENT-03", "depends_on", false, 1), "DEC-EVENT-03")
        ),
        s!(G4, "find nodes about retention", |g| text(g, "retention")),
        s!(G4, "everything except decisions and behaviors", |g| minus(
            &all(g),
            &of_types(g, &["decision", "behavior"])
        )),
        s!(
            G4,
            "how are Import Bank File and Trial Balance connected? show all paths",
            |g| dsl(g, json!({"op":"path","from":"INGEST-01","to":"REPORTING-01"}))
        ),
        s!(G4, "policies and the behaviors they constrain", |g| {
            let pol = of_types(g, &["policy"]);
            union(&pol, &inter(&of_types(g, &["behavior"]), &constrained_by_any(g, &pol)))
        }),
        s!(G4, "the Report Export feature with all its contents", |g| inside(
            g,
            "REPORT-EXPORT"
        )),
        // graph 08: product suite
        s!(G8, "all pipeline stages", |g| of_types(g, &["pipeline"])),
        s!(G8, "ui contracts and data models", |g| of_types(
            g,
            &["ui_contract", "data_model"]
        )),
        s!(
            G8,
            "what depends on Unit Stage, transitively, without Unit Stage itself",
            |g| without(reach(g, "PIPE-UNIT-01", "depends_on", false, 99), "PIPE-UNIT-01")
        ),
        s!(G8, "behaviors of the Tasks feature", |g| inter(
            &of_types(g, &["behavior"]),
            &inside(g, "TASKS")
        )),
        s!(
            G8,
            "everything directly connected to Prod Stage, plus Prod Stage",
            |g| within(g, "PIPE-PROD-01", 1)
        ),
        s!(G8, "policies together with the behaviors they constrain", |g| {
            let pol = of_types(g, &["policy"]);
            union(&pol, &inter(&of_types(g, &["behavior"]), &constrained_by_any(g, &pol)))
        }),
        s!(G8, "which nodes were derived_from something?", |g| with_edge(
            g,
            "derived_from"
        )),
        s!(G8, "anything about WCAG", |g| text(g, "wcag")),
        s!(G8, "policy nodes without any constraints", |g| inter(
            &of_types(g, &["policy"]),
            &dsl(g, json!({"op":"not","arg":{"op":"has_constraints"}}))
        )),
        s!(
            G8,
            "Build Stage and everything that has to run before it, transitively",
            |g| reach(g, "PIPE-BUILD-01", "depends_on", true, 99)
        ),
        s!(G8, "layers and foundations", |g| of_types(g, &["layer", "foundation"])),
        s!(G8, "everything that Integrations contains", |g| inside(g, "CONNECT")),
        // hold-out scenarios, written after the prompt was tuned
        s!(G3, "what are the immediate neighbours of Core Platform?", |g| within(
            g, "PLATFORM", 1
        )),
        s!(G3, "everything involved in implements relationships", |g| with_edge(
            g,
            "implements"
        )),
        s!(G4, "all domain and foundation nodes", |g| of_types(
            g,
            &["domain", "foundation"]
        )),
        s!(
            G4,
            "Financial Reporting together with everything it depends on, transitively",
            |g| reach(g, "REPORTING", "depends_on", true, 99)
        ),
        s!(G8, "behaviors inside the Billing feature", |g| inter(
            &of_types(g, &["behavior"]),
            &inside(g, "BILLING")
        )),
        s!(G8, "search for webhook", |g| text(g, "webhook")),
        s!(G8, "nodes that have no constraints and are not decisions", |g| minus(
            &dsl(g, json!({"op":"not","arg":{"op":"has_constraints"}})),
            &of_types(g, &["decision"])
        )),
    ]
}

// ---- tiny blocking HTTP client -----------------------------------------------------------

fn post_json(url: &str, body: &Value, timeout: Duration) -> Result<Value, String> {
    let hostport = url.trim_start_matches("http://").trim_end_matches('/');
    let mut s = TcpStream::connect(hostport).map_err(|e| format!("connect {hostport}: {e}"))?;
    s.set_read_timeout(Some(timeout)).ok();
    let b = body.to_string();
    write!(s, "POST /api/llm HTTP/1.1\r\nHost: {hostport}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len())
        .map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| format!("read: {e}"))?;
    let raw = String::from_utf8_lossy(&raw).to_string();
    let (head, mut payload) = raw.split_once("\r\n\r\n").ok_or("bad HTTP reply")?;
    let owned;
    if head.to_lowercase().contains("transfer-encoding: chunked") {
        let mut out = String::new();
        let mut rest = payload;
        while let Some((len, tail)) = rest.split_once("\r\n") {
            let n = usize::from_str_radix(len.trim(), 16).unwrap_or(0);
            if n == 0 {
                break;
            }
            out.push_str(&tail[..n]);
            rest = &tail[n + 2..];
        }
        owned = out;
        payload = &owned;
    }
    let v: Value = serde_json::from_str(payload).map_err(|e| format!("bad JSON reply: {e}: {payload}"))?;
    match v["text"].as_str() {
        Some(t) => Ok(json!(t)),
        None => Err(v["error"].as_str().unwrap_or("no text").to_string()),
    }
}

/// Runs in normal `cargo test`: the table is sound and disjoint from the prompt's few-shot examples.
#[test]
fn scenarios_are_sound_and_disjoint_from_the_prompt() {
    let graphs: Vec<(&str, Graph)> = [G3, G4, G8].iter().map(|n| (*n, load_example(n))).collect();
    assert!(scenarios().len() >= 30);
    for sc in scenarios() {
        let g = &graphs.iter().find(|x| x.0 == sc.graph).unwrap().1;
        assert!(!(sc.expect)(g).is_empty(), "empty expectation: {}", sc.query);
        let prompt = sgui_core::nl_filter::system_prompt_for(g, sc.query).to_lowercase();
        assert!(
            !prompt.contains(&sc.query.to_lowercase()),
            "scenario appears in prompt: {}",
            sc.query
        );
    }
}

#[test]
#[ignore]
fn nl_filter_eval() {
    if std::env::var("SGUI_LLM_EVAL").as_deref() != Ok("1") {
        eprintln!("skipped: set SGUI_LLM_EVAL=1");
        return;
    }
    let url = std::env::var("SGUI_EVAL_URL").unwrap_or_else(|_| "http://127.0.0.1:18790".into());
    let flt = std::env::var("SGUI_EVAL_FILTER").unwrap_or_default();
    let limit: usize = std::env::var("SGUI_EVAL_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usize::MAX);
    let min: f64 = std::env::var("SGUI_EVAL_MIN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.9);
    let budget = Duration::from_secs(
        std::env::var("SGUI_EVAL_BUDGET_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(u64::MAX / 4),
    );
    let timeout = Duration::from_secs(
        std::env::var("SGUI_EVAL_CALL_TIMEOUT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(240),
    );
    let graphs: Vec<(&str, Graph)> = [G3, G4, G8].iter().map(|n| (*n, load_example(n))).collect();
    let started = Instant::now();
    let (mut n, mut first, mut fixed, mut calls) = (0usize, 0usize, 0usize, 0usize);
    let mut lat = Duration::ZERO;
    let mut fails = vec![];
    for sc in scenarios()
        .into_iter()
        .filter(|s| s.graph.contains(&flt) || s.query.contains(&flt))
        .take(limit)
    {
        if started.elapsed() > budget {
            eprintln!("budget exhausted");
            break;
        }
        let g = &graphs.iter().find(|x| x.0 == sc.graph).unwrap().1;
        let want = (sc.expect)(g);
        assert!(
            !want.is_empty() || sc.query.contains("no constraints"),
            "empty expectation: {}",
            sc.query
        );
        let t = Instant::now();
        let mut replies: Vec<String> = vec![];
        let r = resolve(
            g,
            |system, msgs: &[Msg]| {
                let m: Vec<Value> = msgs
                    .iter()
                    .map(|m| json!({"role": if m.role == Role::User {"user"} else {"assistant"}, "content": m.content}))
                    .collect();
                let r = post_json(&url, &json!({"system": system, "messages": m}), timeout)
                    .map(|v| v.as_str().unwrap().to_string());
                if let Ok(t) = &r {
                    replies.push(t.clone());
                }
                r
            },
            sc.query,
            2,
        );
        let dt = t.elapsed();
        n += 1;
        lat += dt;
        let (attempts, ok, detail) = match &r {
            Ok(res) => {
                let got: Set = matched_ids(g, &res.filter).into_iter().collect();
                let ok = got == want;
                let d = if ok {
                    String::new()
                } else {
                    format!(
                        "got {} ids, want {}; extra {:?}; missing {:?}\n    json: {}",
                        got.len(),
                        want.len(),
                        got.difference(&want).take(5).collect::<Vec<_>>(),
                        want.difference(&got).take(5).collect::<Vec<_>>(),
                        res.json
                    )
                };
                (res.attempts, ok, d)
            }
            Err(f) => (
                f.attempts,
                false,
                format!(
                    "unresolved: {:?}\n    last reply: {}",
                    f.errors,
                    f.reply.replace('\n', " ")
                ),
            ),
        };
        calls += attempts;
        if ok && attempts == 1 {
            first += 1;
        }
        if ok {
            fixed += 1;
        }
        println!(
            "[{}] {:>2} attempts {:>5.1}s  {} | {}",
            if ok { "ok  " } else { "FAIL" },
            attempts,
            dt.as_secs_f32(),
            &sc.graph[..2],
            sc.query
        );
        if std::env::var("SGUI_EVAL_VERBOSE").is_ok() {
            println!("    replies: {replies:#?}");
        }
        if !ok {
            println!("    {detail}");
            fails.push(sc.query);
        }
    }
    let f = |x: usize| x as f64 / n.max(1) as f64;
    println!(
        "\nscenarios {n}: first-try {:.0}% ({first}), with repair {:.0}% ({fixed}), avg attempts {:.2}, avg latency {:.1}s, total {:.0}s",
        100.0 * f(first), 100.0 * f(fixed), calls as f64 / n.max(1) as f64, lat.as_secs_f64() / n.max(1) as f64, started.elapsed().as_secs_f64()
    );
    assert!(
        f(fixed) >= min,
        "with-repair pass rate {:.2} < {min}: {fails:?}",
        f(fixed)
    );
}
