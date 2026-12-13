//! Generated graphs 05-10 (seeded, deterministic; port of tools/gen.js).
use crate::kit::*;
use crate::vocab::*;
use crate::Graph;
use serde_json::{json, Value};

type R<'a> = &'a mut dyn FnMut() -> f64;
/// A behavior created by `add_behaviors`: (id, noun).
type Beh = (String, String);

fn pick<'a, T>(r: R, a: &'a [T]) -> &'a T {
    &a[(r() * a.len() as f64).floor() as usize]
}
fn cnt(r: R, x: f64) -> usize {
    x.floor() as usize + usize::from(r() < x % 1.0)
}
fn fm(s: &str, n: &str) -> String {
    s.replace("{N}", &title(n)).replace("{n}", n)
}

/// Adds `count` behaviors to feature `fid`. `prev` = behaviors of earlier features (for cross deps).
#[allow(clippy::too_many_arguments)]
fn add_behaviors(
    g: &mut G,
    r: R,
    fid: &str,
    nouns: &[String],
    count: usize,
    fi: usize,
    prev: &[Vec<Beh>],
    cross: f64,
    chain: f64,
) -> Vec<Beh> {
    let w = if count > 99 { 3 } else { 2 };
    let nn = nouns.len();
    let mut out: Vec<Beh> = Vec::new();
    for s in 0..count {
        let noun = &nouns[s % nn];
        let round = s / nn;
        let ti = if round == 0 {
            0
        } else {
            (round - 1 + fi * 5) % (TPL.len() - 1) + 1
        };
        let id = format!("{fid}-{s1:0w$}", s1 = s + 1);
        let (t, e) = TPL[ti];
        g.add(beh(&id, &fm(t, noun), &fm(e, noun), &[]));
        g.link(fid, "contains", [&id]);
        if round > 0 {
            g.link(&id, "depends_on", [&out[s % nn].0]);
        }
        if s > 0 && r() < chain {
            g.link(&id, "depends_on", [&out[s - 1].0]);
        }
        if fi > 0 {
            let mut k = cnt(r, cross);
            while k > 0 {
                let (a, b) = (r(), r());
                let ix = fi as isize - 1 - (a * b * fi as f64).floor() as isize;
                if let Some(f) = usize::try_from(ix)
                    .ok()
                    .and_then(|i| prev.get(i))
                    .filter(|f| !f.is_empty())
                {
                    let p = pick(r, f.as_slice()).0.clone();
                    g.link(&id, "depends_on", [p]);
                }
                k -= 1;
            }
        }
        out.push((id, noun.clone()));
    }
    out
}

const CATS: [&str; 4] = ["stack", "pattern", "architecture", "interface"];

/// Decision templates (DECS in gen.js): [title, statement, rationale] for category `cat` variant `w`.
fn decs(cat: &str, w: usize, a: &str) -> [String; 3] {
    let t = |x: String, y: String, z: &str| [x, y, z.to_string()];
    match (cat, w) {
        ("architecture", 0) => t(
            format!("{a} Is A Module"),
            format!(
                "The {a} capability is a module with a public interface; no other module reads its tables directly."
            ),
            "Explicit boundaries keep the monolith splittable later.",
        ),
        ("architecture", _) => t(
            format!("{a} Runs As A Service"),
            format!("The {a} capability is deployed as its own service with a dedicated database schema."),
            "The owning team releases on its own cadence.",
        ),
        ("stack", 0) => t(
            format!("{a} Persistence On PostgreSQL"),
            format!("{a} data is stored in PostgreSQL accessed through a typed query layer."),
            "PostgreSQL is already operated by the team.",
        ),
        ("stack", _) => t(
            format!("{a} Cache In Redis"),
            format!("{a} read paths use Redis with explicit TTLs and invalidation on write."),
            "Read traffic is two orders of magnitude above writes.",
        ),
        ("pattern", 0) => t(
            format!("{a} Emits Domain Events"),
            format!("{a} state changes are published as immutable domain events via a transactional outbox."),
            "Other capabilities react without coupling to internals.",
        ),
        ("pattern", _) => t(
            format!("{a} Uses Optimistic Concurrency"),
            format!("{a} updates carry a version number; stale writes are rejected with 409."),
            "Users edit concurrently and silent overwrites are unacceptable.",
        ),
        ("interface", 0) => t(
            format!("{a} REST Interface"),
            format!("{a} exposes REST and JSON endpoints under a versioned path prefix."),
            "Clients already speak REST.",
        ),
        _ => t(
            format!("{a} Cursor Pagination"),
            format!("{a} list endpoints use opaque cursors instead of page numbers."),
            "Offsets become slow and unstable on large, changing collections.",
        ),
    }
}

// contract factories for area/noun
fn mk_dom(id: &str, a: &str, n: &str) -> Obj {
    con("domain", id, &title(n), &format!("A {n} belongs to exactly one tenant, has a stable identifier and a lifecycle managed by the {a} capability."), o().c(&[&format!("A {n} is never shared across tenants")]).v(vs(&[&format!("npm test -- --grep {id}")])))
}
fn mk_dm(id: &str, n: &str) -> Obj {
    con(
        "data_model",
        id,
        &format!("{} Table", title(n)),
        &format!(
            "The {n} entity is stored in table `{}s` with a uuid primary key, tenant_id, created_at and updated_at.",
            snake(n)
        ),
        o().c(&[
            "All foreign keys are indexed",
            "Deletes are soft deletes via deleted_at",
        ])
        .v(vs(&[&format!(r#"psql -c "\d {}s""#, snake(n))])),
    )
}
fn mk_api(id: &str, n: &str) -> Obj {
    let k = kebab(n);
    con("api_contract", id, &format!("{} API", title(n)), &format!("GET /api/v1/{k}s lists, POST creates, and GET/PATCH/DELETE /api/v1/{k}s/{{id}} read, update and delete {n} resources."),
        o().c(&["List responses are cursor paginated", "Unknown ids return 404"]).v(json!([{ "kind": "http", "method": "GET", "url": format!("http://localhost:3000/api/v1/{k}s"), "expectStatus": 200 }])))
}
fn mk_ui(id: &str, a: &str, n: &str) -> Obj {
    con(
        "ui_contract",
        id,
        &format!("{a} {} List", title(n)),
        &format!(
            "The {n} list renders loading, empty, error and populated states, with keyboard-reachable row actions."
        ),
        o().c(&["Empty state offers a primary create action"])
            .v(vobs(&format!("The {n} list shows all four states in Storybook"))),
    )
}

struct Prod {
    seed: u32,
    total: usize,
    features: usize,
    cross: f64,
    chain: f64,
    rich: f64,
    extra_impl: f64,
    n_pol: usize,
    dir: &'static str,
    name: &'static str,
    descr: &'static str,
}

fn token_pin(id: &str) -> Value {
    json!([{ "id": id, "sha256": sha(id) }])
}

// ---------- generic product (08, 09, 10) ----------
fn product(p: Prod) -> Graph {
    let Prod {
        seed,
        total,
        features,
        cross,
        chain,
        rich,
        extra_impl,
        n_pol,
        dir,
        name,
        descr,
    } = p;
    let mut rr = rng(seed);
    let r: R = &mut rr;
    let mut g = G::new();
    const QP: [(&str, &str); 6] = [
        ("", ""),
        ("ADM-", "Admin "),
        ("MOB-", "Mobile "),
        ("PTR-", "Partner "),
        ("ENT-", "Enterprise "),
        ("LAB-", "Labs "),
    ];
    // layers + shared governance (small closures keep the integrity check fast)
    for (id, t, d) in [
        ("PLATFORM", "Core Platform", "Runtime, gateway and security baseline."),
        ("DATA", "Data Layer", "Persistence and storage conventions."),
        ("UI-KIT", "UI Kit", "Shared visual language and components."),
        (
            "OPS",
            "Delivery And Operations",
            "Build, release and verification machinery.",
        ),
    ] {
        g.add(grp("layer", id, t, d));
    }
    for (id, t, cat, st, why) in [
        (
            "DEC-PLAT-01",
            "Modular Monolith Core",
            "architecture",
            "The backend ships as one deployable with one module per capability.",
            "Operational simplicity outweighs independent scaling at the current size.",
        ),
        (
            "DEC-PLAT-02",
            "Transactional Outbox Events",
            "pattern",
            "State changes publish domain events through a transactional outbox.",
            "Avoids lost events between database and broker.",
        ),
        (
            "DEC-DATA-01",
            "PostgreSQL As System Of Record",
            "stack",
            "PostgreSQL is the system of record for all transactional data.",
            "Mature tooling and strong consistency.",
        ),
        (
            "DEC-UI-01",
            "Token-Driven Components",
            "interface",
            "Components consume design tokens as CSS custom properties and never hard-code colours.",
            "Theming and dark mode become configuration.",
        ),
    ] {
        g.add(con("decision", id, t, st, o().cat(cat).why(why)));
    }
    g.link("PLATFORM", "contains", ["DEC-PLAT-01", "DEC-PLAT-02"]);
    g.link("DATA", "contains", ["DEC-DATA-01"]);
    g.link("UI-KIT", "contains", ["DEC-UI-01"]);
    for (id, t, st, v, d, l) in [
        (
            "FND-REPO-01",
            "Repository Scaffolding",
            "The repository has src/, tests/ and package.json with lint, test and build scripts.",
            &["test -d src", "test -d tests", "grep -q '\"build\"' package.json"][..],
            "DEC-PLAT-01",
            "PLATFORM",
        ),
        (
            "FND-DB-01",
            "Migration Tooling",
            "migrations/ holds ordered SQL files applied by `npm run migrate`.",
            &["test -d migrations"][..],
            "DEC-DATA-01",
            "DATA",
        ),
        (
            "FND-CI-01",
            "CI Workflow",
            "A CI workflow file runs lint, test and build on every push.",
            &["test -f .github/workflows/ci.yml"][..],
            "DEC-PLAT-01",
            "OPS",
        ),
    ] {
        g.add(con(
            "foundation",
            id,
            t,
            st,
            o().v(vs(v))
                .why("Agents need stable scaffolding to anchor generated code."),
        ));
        g.link(id, "depends_on", [d]);
        g.link(l, "contains", [id]);
        g.link(l, "depends_on", [id]);
    }
    for l in ["UI-KIT", "DATA", "OPS"] {
        g.link(l, "depends_on", ["PLATFORM"]);
    }
    for d in ["DEC-PLAT-01", "DEC-PLAT-02"] {
        g.link(d, "constrains", ["PLATFORM"]);
    }
    g.link("DEC-DATA-01", "constrains", ["DATA"]);
    g.link("DEC-UI-01", "constrains", ["UI-KIT"]);
    g.add(con(
        "artifact",
        "ART-TOKENS-01",
        "Design Token Export (Pinned)",
        "Pinned export of the design token source.",
        o().x(
            "artifact",
            json!({ "sha256": sha("ART-TOKENS-01"), "source": "figma://file/tokens", "format": "tokens-studio-json" }),
        )
        .v(vs(&["specgraph verify-artifacts --id ART-TOKENS-01"])),
    ));
    g.link("UI-KIT", "contains", ["ART-TOKENS-01"]);
    for (i, t) in [
        "Colour Palette",
        "Typography Scale",
        "Spacing Scale",
        "Radius And Elevation",
        "Motion Timing",
        "Breakpoints",
    ]
    .iter()
    .enumerate()
    {
        let id = format!("DT-GLOBAL-{}", pad(i + 1));
        let lt = t.to_lowercase();
        g.add(con(
            "design_token",
            &id,
            t,
            &format!("The {lt} is defined once in the token source and consumed as CSS custom properties."),
            o().c(&["No component hard-codes values covered by this token"])
                .v(vobs(&format!("CSS audit finds no literals duplicating {lt}")))
                .x("pins", token_pin("ART-TOKENS-01")),
        ));
        g.link(&id, "derived_from", ["ART-TOKENS-01"]);
        g.link("UI-KIT", "contains", [&id]);
    }
    let stages = ["LINT", "UNIT", "BUILD", "E2E", "STAGING", "PROD"];
    let mut pipes: Vec<String> = Vec::new();
    for (i, s) in stages.iter().enumerate() {
        let id = format!("PIPE-{s}-01");
        let ls = s.to_lowercase();
        g.add(con(
            "pipeline",
            &id,
            &format!("{} Stage", title(&ls)),
            &format!("The {ls} stage runs on every merge and must pass before the next stage starts."),
            o().v(vs(&[&format!("make {ls}")])),
        ));
        g.link("OPS", "contains", [&id]);
        if i > 0 {
            g.link(&id, "depends_on", [format!("PIPE-{}-01", stages[i - 1])]);
        }
        pipes.push(id);
    }
    g.add(con("equivalence_contract", "EQ-SYS-01", "System Equivalence", "Two manifestations are equivalent when all behavior verifications and hard policies pass and the performance budget holds.",
        o().c(&["Soft policy violations do not break equivalence"]).v(vcmd("make equivalence"))));
    g.link("EQ-SYS-01", "verified_by", &pipes[2..]);
    let pols = &POLS[..n_pol];
    for (k, t, sev, st, cmd) in pols {
        g.add(con("policy", &format!("POL-{k}"), t, st, o().sev(sev).v(vcmd(cmd))));
    }
    // features and per-feature contracts
    let mut fs: Vec<String> = Vec::new();
    let mut area_of: Vec<(String, Vec<String>)> = Vec::new(); // (prefixed name, nouns)
    for i in 0..features {
        let area = &AREAS[i % AREAS.len()];
        let (pc, pn) = QP[i / AREAS.len()];
        let code = format!("{pc}{}", area.code);
        let an = format!("{pn}{}", area.name);
        g.add(grp(
            "feature",
            &code,
            &an,
            &format!("{an} capability: {}.", area.nouns.join(", ")),
        ));
        g.link(&code, "depends_on", ["PLATFORM"]);
        if r() < 0.6 {
            g.link(&code, "depends_on", ["DATA"]);
        }
        if r() < 0.6 {
            g.link(&code, "depends_on", ["UI-KIT"]);
        }
        let mut k = cnt(r, cross);
        while k > 0 && i > 0 {
            let j = (r() * i as f64).floor() as usize;
            g.link(&code, "depends_on", [&fs[j]]);
            k -= 1;
        }
        fs.push(code.clone());
        area_of.push((an.clone(), area.nouns.iter().map(|s| s.to_string()).collect()));
        let n0 = area.nouns[0];
        let mut k = 0;
        while k < cnt(r, 1.0 + rich) {
            let cat = CATS[(i + k) % 4];
            let w = (r() * 2.0).floor() as usize;
            let f = decs(cat, w, &an);
            let id = format!("DEC-{code}-{}", pad(k + 1));
            g.add(con("decision", &id, &f[0], &f[1], o().cat(cat).why(&f[2])));
            g.link(&id, "constrains", [&code]);
            if k > 0 && r() < 0.5 {
                g.link(&id, "supersedes", [format!("DEC-{code}-{}", pad(k))]);
            }
            k += 1;
        }
        for (k, n) in area.nouns.iter().enumerate() {
            if r() < rich {
                let id = format!("DOM-{code}-{}", pad(k + 1));
                g.add(mk_dom(&id, &an, n));
                g.link(&id, "constrains", [&code]);
            }
        }
        if r() < rich {
            let id = format!("DM-{code}-01");
            g.add(mk_dm(&id, n0));
            g.link(&id, "depends_on", ["DATA"]);
            g.link("DATA", "contains", [&id]);
        }
        if r() < rich {
            let id = format!("API-{code}-01");
            g.add(mk_api(&id, n0));
            if g.has(&format!("DM-{code}-01")) {
                g.link(&id, "depends_on", [format!("DM-{code}-01")]);
            } else {
                g.link(&id, "depends_on", ["DATA"]);
            }
        }
        if r() < rich * 0.8 {
            let id = format!("UI-{code}-01");
            g.add(mk_ui(&id, &an, n0));
        }
    }
    // policies constrain layers and a share of features
    for (i, (k, ..)) in pols.iter().enumerate() {
        let id = format!("POL-{k}");
        if i < 4 {
            g.link(&id, "constrains", [["PLATFORM", "DATA", "UI-KIT", "OPS"][i]]);
        }
        let m = 1.max((features as f64 / (3 + i % 5) as f64).ceil() as usize);
        for _ in 0..m {
            let t = pick(r, fs.as_slice()).clone();
            g.link(&id, "constrains", [t]);
        }
    }
    // behaviors fill the remaining budget
    assert!(
        total >= g.size() && total - g.size() >= features,
        "{dir}: total too small"
    );
    let left = total - g.size();
    let mut prev: Vec<Vec<Beh>> = Vec::new();
    for (i, code) in fs.iter().enumerate() {
        let count = left / features + usize::from(i < left % features);
        let (_, nouns) = &area_of[i];
        let bs = add_behaviors(&mut g, r, code, nouns, count, i, &prev, cross, chain);
        prev.push(bs.clone());
        // the feature's first behavior realises the UI contract and is verified end to end (ui_contract -> pipeline is not allowed)
        if let Some((b0, _)) = bs.first() {
            let ui = format!("UI-{code}-01");
            if g.has(&ui) {
                g.link(b0, "implements", [ui]);
                g.link(b0, "verified_by", [&pipes[3]]);
            }
        }
        for (bid, noun) in &bs {
            let dom = nouns
                .iter()
                .position(|x| x == noun)
                .map(|k| format!("DOM-{code}-{}", pad(k + 1)))
                .filter(|d| g.has(d));
            g.link(bid, "implements", dom);
            let api = format!("API-{code}-01");
            let api = if g.has(&api) { api } else { String::new() };
            if r() < 0.25 {
                g.link(bid, "implements", [api]);
            }
            if r() < 0.05 {
                let p = pick(r, pipes.as_slice()).clone();
                g.link(bid, "verified_by", [p]);
            }
            if r() < 0.08 + 0.1 * cross {
                let d = format!("DEC-{code}-01");
                if g.has(&d) {
                    g.link(bid, "depends_on", [d]);
                }
            }
            if extra_impl > 0.0 && r() < extra_impl {
                let j = (r() * fs.len() as f64).floor() as usize;
                let dd = format!("DOM-{}-01", fs[j]);
                if g.has(&dd) {
                    g.link(bid, "implements", [dd]);
                }
            }
        }
        for k in 1..=2 {
            let d = format!("DEC-{code}-{}", pad(k));
            if g.has(&d) && !bs.is_empty() {
                let t = pick(r, bs.as_slice()).0.clone();
                g.link(&d, "constrains", [t]);
            }
        }
    }
    Graph {
        dir,
        title: name,
        description: descr,
        root: None,
        g,
    }
}

// ---------- 05 data-model / api heavy (~80): Clinic ----------
fn clinic() -> Graph {
    let mut g = G::new();
    g.add(grp(
        "layer",
        "DATA",
        "Data Layer",
        "Relational schema for the clinic platform.",
    ));
    g.add(con(
        "decision",
        "DEC-DATA-01",
        "PostgreSQL With Row-Level Security",
        "All tables live in PostgreSQL and enforce tenant isolation with row-level security policies.",
        o().cat("stack")
            .why("Tenant isolation must hold even if application code forgets a filter."),
    ));
    g.link("DATA", "contains", ["DEC-DATA-01"]);
    g.link("DEC-DATA-01", "constrains", ["DATA"]);
    let id = |p: &str, n: &str| format!("{p}-{}", n.replace(' ', "-").to_uppercase());
    for (n, cols, fks) in CLINIC_E {
        let tn = format!("{}s", snake(n));
        let mut cons: Vec<String> = fks
            .iter()
            .map(|f| {
                format!(
                    "{}.{}_id references {}s(id) with ON DELETE RESTRICT",
                    snake(n),
                    snake(f),
                    snake(f)
                )
            })
            .collect();
        cons.push("Row-level security restricts rows to the current tenant".into());
        g.add(con(
            "data_model",
            &id("DM", n),
            &format!("{} Table", title(n)),
            &format!(
                "Table `{tn}` has columns id uuid primary key, {}, created_at timestamptz and updated_at timestamptz.",
                cols.join(", ")
            ),
            o().cs(cons).v(vs(&[&format!(r#"psql -c "\d {tn}""#)])),
        ));
        g.link("DATA", "contains", [id("DM", n)]);
        g.link(&id("DM", n), "depends_on", fks.iter().map(|f| id("DM", f)));
        g.add(mk_api(&id("API", n), n));
        g.link(&id("API", n), "depends_on", [id("DM", n)]);
    }
    for (e, n) in CLINIC_EV {
        let i = format!("API-EVT-{}", e.replace(' ', "-").to_uppercase());
        g.add(con(
            "api_contract",
            &i,
            &format!("{} Event", title(e)),
            &format!("The {e} event is published as JSON with fields id, tenant_id, occurred_at and the {n} id."),
            o().c(&[
                "Events are delivered at least once",
                "Payloads never include free-text clinical content",
            ])
            .v(vcmd(&format!("npm run test:contract -- {}", kebab(e)))),
        ));
        g.link(&i, "depends_on", [id("DM", n)]);
    }
    for (k, t, st) in CLINIC_DOM {
        g.add(con("domain", &format!("DOM-{k}-01"), t, st, o()));
    }
    for (c, t, d) in CLINIC_FE {
        g.add(grp("feature", c, t, d));
        g.link(c, "depends_on", ["DATA"]);
    }
    // triage urgency is assigned at intake: scheduling needs the concept
    g.link("SCHED", "depends_on", ["DOM-TRIAGE-01"]);
    g.link("RECORDS", "depends_on", ["SCHED"]);
    g.link("BILLING", "depends_on", ["SCHED"]);
    g.link("PORTAL", "depends_on", ["SCHED", "RECORDS"]);
    for (f, rows) in CLINIC_B {
        for (i, (t, e, api, dom, dep)) in rows.iter().enumerate() {
            let bid = format!("{f}-{}", pad(i + 1));
            g.add(beh(&bid, t, e, &[]));
            g.link(f, "contains", [&bid]);
            g.link(&bid, "implements", [api, dom]);
            if let Some(d) = dep {
                g.link(&bid, "depends_on", [format!("{f}-{}", pad(d + 1))]);
            } else if i == 0 && *f != "SCHED" {
                g.link(&bid, "depends_on", ["SCHED-01"]);
            }
        }
    }
    g.link("API-EVT-APPOINTMENT-BOOKED", "depends_on", ["API-APPOINTMENT"]);
    for (i, t, cat, st, why, c) in CLINIC_DEC {
        g.add(con("decision", i, t, st, o().cat(cat).why(why)));
        g.link(i, "constrains", c.iter());
    }
    for (k, t, sev, st) in CLINIC_POL {
        let id = format!("POL-{k}");
        g.add(con("policy", &id, t, st, o().sev(sev).v(vpol(&id))));
    }
    g.link("POL-PHI-01", "constrains", ["DATA"]);
    g.link("POL-PHI-02", "constrains", ["RECORDS", "PORTAL"]);
    g.link("POL-API-01", "constrains", ["SCHED", "RECORDS", "BILLING", "PORTAL"]);
    for (i, t, st, v, d) in CLINIC_FND {
        g.add(con("foundation", i, t, st, o().v(vs(v))));
        g.link(i, "depends_on", [d]);
    }
    g.link("DATA", "depends_on", ["FND-DB-01"]);
    Graph {
        dir: "05-data-api-heavy",
        title: "Clinic Platform (data model and API heavy)",
        description: "Data models, REST and event contracts, domain concepts and behaviors for a clinic system.",
        root: None,
        g,
    }
}

// ---------- 06 design tokens / UI contracts (~100): Design system ----------
fn design_system() -> Graph {
    let mut g = G::new();
    g.add(grp(
        "layer",
        "TOKENS",
        "Design Tokens",
        "Foundational values every component consumes.",
    ));
    for (c, t, d) in [
        ("DS-INPUT", "Input Components", "Form controls and fields."),
        (
            "DS-OVERLAY",
            "Overlay Components",
            "Dialogs, popovers and transient messages.",
        ),
        (
            "DS-LAYOUT",
            "Layout And Navigation",
            "Structure, navigation and data display.",
        ),
    ] {
        g.add(grp("feature", c, t, d));
    }
    g.add(con("artifact", "ART-FIGMA-01", "Figma Token Export (Pinned)", "Pinned export of the Figma variable collections.",
        o().x("artifact", json!({ "sha256": sha("ART-FIGMA-01"), "source": "figma://file/design-system?node-id=variables", "format": "tokens-studio-json" })).v(vs(&["specgraph verify-artifacts --id ART-FIGMA-01"]))));
    g.add(con("artifact", "ART-ICONS-01", "Icon Set (Pinned)", "Pinned SVG sprite of the 240 product icons.",
        o().x("artifact", json!({ "sha256": sha("ART-ICONS-01"), "source": "https://assets.example.com/icons-v3.svg", "format": "svg-sprite" })).v(vs(&["specgraph verify-artifacts --id ART-ICONS-01"]))));
    let mut tid: Vec<(&str, String)> = Vec::new();
    for (i, (g2, t, st)) in DS_T.iter().enumerate() {
        let id = format!("DT-{g2}-{}", pad(DS_T[..i].iter().filter(|x| x.0 == *g2).count() + 1));
        tid.push((*g2, id.clone()));
        let mut opt = o()
            .c(&["Components reference this token and never copy its literal values"])
            .v(vobs(&format!(
                "Stylelint reports no literals duplicating {}",
                t.to_lowercase()
            )));
        if *g2 == "COLOR" || *g2 == "TYPE" {
            opt = opt.x("pins", token_pin("ART-FIGMA-01"));
        }
        g.add(con("design_token", &id, t, st, opt));
        g.link("TOKENS", "contains", [&id]);
        if *g2 == "COLOR" || *g2 == "TYPE" {
            g.link(&id, "derived_from", ["ART-FIGMA-01"]);
        }
    }
    let ids: std::collections::HashMap<&str, String> = DS_C.iter().map(|c| (c.0, format!("UI-{}-01", c.0))).collect();
    for (k, t, f, st, toks, deps) in DS_C {
        let id = &ids[k];
        g.add(con("ui_contract", id, &format!("{t} Contract"), st,
            o().c(&["All visual values come from design tokens", "Every interactive state is reachable by keyboard"])
                .v(json!([{ "kind": "observation", "description": format!("{t} stories render all states without console errors") }, format!("npm run test:a11y -- {}", k.to_lowercase())]))));
        g.link(f, "contains", [id]);
        let mut d: Vec<String> = deps.iter().map(|d| ids.get(d).cloned().unwrap_or_default()).collect();
        d.push("TOKENS".into());
        g.link(id, "depends_on", d);
        for gr in toks.iter() {
            let first = &tid.iter().find(|x| x.0 == *gr).unwrap().1;
            g.link(first, "constrains", [id]);
        }
    }
    g.link("UI-ICONBTN-01", "depends_on", ["ART-ICONS-01"]);
    for f in ["DS-INPUT", "DS-OVERLAY", "DS-LAYOUT"] {
        g.link(f, "depends_on", ["TOKENS"]);
    }
    g.link("DS-OVERLAY", "depends_on", ["DS-INPUT"]);
    for (i, (f, t, e, imp)) in DS_BH.iter().enumerate() {
        let id = format!("{f}-{}", pad(i + 1));
        g.add(beh(&id, t, e, &[]));
        g.link(f, "contains", [&id]);
        g.link(&id, "implements", imp.iter());
    }
    for (k, t, sev, st, v, c) in DS_POL {
        let id = format!("POL-{k}");
        g.add(con("policy", &id, t, st, o().sev(sev).v(vcmd(v))));
        g.link(&id, "constrains", c.iter());
    }
    for (i, t, cat, st, why, c) in DS_DEC {
        g.add(con("decision", i, t, st, o().cat(cat).why(why)));
        g.link(i, "constrains", c.iter());
    }
    g.link("TOKENS", "depends_on", ["ART-FIGMA-01"]);
    Graph {
        dir: "06-design-system",
        title: "Design System (tokens and UI contracts)",
        description:
            "Design tokens derived from pinned artifacts, 40 UI component contracts and accessibility behaviors.",
        root: None,
        g,
    }
}

// ---------- 07 pipeline / artifact / equivalence (~150): Data platform delivery ----------
fn pipeline() -> Graph {
    let mut rr = rng(7);
    let r: R = &mut rr;
    let mut g = G::new();
    g.add(grp(
        "layer",
        "BUILD",
        "Build And Verify",
        "Pipeline stages that build and verify a candidate release.",
    ));
    g.add(grp(
        "layer",
        "RELEASE",
        "Release And Operate",
        "Stages that deploy, observe and archive a release.",
    ));
    for (k, t, src, fmt) in PIPE_AR {
        let id = format!("ART-{k}");
        g.add(con(
            "artifact",
            &id,
            &format!("{t} (Pinned)"),
            &format!("Pinned input: {}.", t.to_lowercase()),
            o().x("artifact", json!({ "sha256": sha(&id), "source": src, "format": fmt }))
                .v(vs(&[&format!("specgraph verify-artifacts --id {id}")])),
        ));
    }
    // artifacts no stage pins are still owned by the layer that uses them
    for (k, ..) in PIPE_AR {
        if !PIPE_ST.iter().any(|s| s.3.contains(k)) {
            let layer = if ["ALERTS", "DASH", "CHANGELOG", "HELM"].contains(k) {
                "RELEASE"
            } else {
                "BUILD"
            };
            g.link(layer, "contains", [format!("ART-{k}")]);
        }
    }
    for (i, (k, t, deps, arts)) in PIPE_ST.iter().enumerate() {
        let id = format!("PIPE-{k}");
        let after = if deps.is_empty() {
            "a trigger".to_string()
        } else {
            deps.iter().map(|d| d.to_lowercase()).collect::<Vec<_>>().join(" and ")
        };
        let mut opt = o()
            .c(&[
                "Stage output is stored as an immutable run artifact",
                "Retries are limited to two and recorded",
            ])
            .v(json!([{ "kind": "command", "command": format!("make stage-{}", kebab(k)), "timeoutSeconds": 1800 }]));
        if !arts.is_empty() {
            opt = opt.x(
                "pins",
                Value::Array(
                    arts.iter()
                        .map(|a| json!({ "id": format!("ART-{a}"), "sha256": sha(&format!("ART-{a}")) }))
                        .collect(),
                ),
            );
        }
        g.add(con(
            "pipeline",
            &id,
            t,
            &format!(
                "The {} stage runs after {after} and fails the pipeline on any error.",
                t.to_lowercase()
            ),
            opt,
        ));
        g.link(if i < 17 { "BUILD" } else { "RELEASE" }, "contains", [&id]);
        g.link(&id, "depends_on", deps.iter().map(|d| format!("PIPE-{d}")));
        g.link(&id, "derived_from", arts.iter().map(|a| format!("ART-{a}")));
    }
    for (k, t, st, ps) in PIPE_EQ {
        let id = format!("EQ-{k}-01");
        g.add(con(
            "equivalence_contract",
            &id,
            t,
            st,
            o().v(vcmd(&format!("make equivalence-{}", kebab(k)))),
        ));
        g.link(&id, "verified_by", ps.iter());
    }
    g.add(con(
        "equivalence_contract",
        "EQ-SYS-01",
        "System Equivalence",
        "Two releases are the same system when every equivalence contract above holds and all hard policies pass.",
        o().v(vcmd("make equivalence")),
    ));
    g.link(
        "EQ-SYS-01",
        "depends_on",
        PIPE_EQ.iter().map(|e| format!("EQ-{}-01", e.0)),
    );
    g.link("EQ-SYS-01", "verified_by", ["PIPE-ARCHIVE"]);
    let mut prev: Vec<Vec<Beh>> = Vec::new();
    for (i, (c, t, d, nouns)) in PIPE_FE.iter().enumerate() {
        g.add(grp("feature", c, t, d));
        g.link(c, "depends_on", ["BUILD"]);
        if i > 0 {
            g.link(c, "depends_on", [PIPE_FE[i - 1].0]);
        }
        let nouns: Vec<String> = nouns.iter().map(|s| s.to_string()).collect();
        let bs = add_behaviors(&mut g, r, c, &nouns, 9, i, &prev, 0.4, 0.25);
        prev.push(bs.clone());
        for (b, _) in &bs {
            if r() < 0.35 {
                let p = *pick(
                    r,
                    &["PIPE-GOLDEN", "PIPE-CONTRACT", "PIPE-INTEG", "PIPE-SMOKE", "PIPE-LOAD"],
                );
                g.link(b, "verified_by", [p]);
            }
        }
    }
    for (k, t, cat, st, why, c) in PIPE_DEC {
        let id = format!("DEC-{k}-01");
        g.add(con("decision", &id, t, st, o().cat(cat).why(why)));
        g.link(&id, "constrains", c.iter());
    }
    g.link("DEC-CAN-01", "depends_on", ["DEC-ENV-01"]);
    g.link("PIPE-CANARY", "depends_on", ["DEC-CAN-01"]);
    g.link("PIPE-IMAGE", "depends_on", ["DEC-ENV-01"]);
    for (k, t, sev, st, c) in PIPE_POL {
        let id = format!("POL-{k}");
        g.add(con("policy", &id, t, st, o().sev(sev).v(vpol(&id))));
        g.link(&id, "constrains", c.iter());
    }
    for (k, t, st, v, d) in PIPE_FND {
        let id = format!("FND-{k}");
        g.add(con("foundation", &id, t, st, o().v(vs(v))));
        g.link(&id, "depends_on", [d]);
    }
    g.link("BUILD", "depends_on", ["FND-REPO", "FND-TOOLS", "FND-MAKE"]);
    g.link("RELEASE", "depends_on", ["BUILD", "FND-IAC", "FND-CI"]);
    Graph {
        dir: "07-pipeline-equivalence",
        title: "Data Platform Delivery (pipelines, artifacts, equivalence)",
        description:
            "Pinned artifacts, a DAG of pipeline stages derived from them and equivalence contracts verified by stages.",
        root: Some("EQ-SYS-01"),
        g,
    }
}

pub fn graphs() -> Vec<Graph> {
    vec![
        clinic(),
        design_system(),
        pipeline(),
        product(Prod {
            seed: 8,
            total: 400,
            features: 22,
            cross: 0.35,
            chain: 0.25,
            rich: 0.8,
            extra_impl: 0.0,
            n_pol: 12,
            dir: "08-product-suite",
            name: "Product Suite (multi-feature)",
            descr: "Large multi-feature SaaS product with all node types and moderate cross-feature coupling.",
        }),
        product(Prod {
            seed: 9,
            total: 1000,
            features: 40,
            cross: 2.2,
            chain: 0.5,
            rich: 1.0,
            extra_impl: 0.15,
            n_pol: 20,
            dir: "09-dense-stress",
            name: "Dense Stress Graph",
            descr: "Highly connected stress graph: many cross-feature dependencies and implements edges.",
        }),
        product(Prod {
            seed: 10,
            total: 2500,
            features: 80,
            cross: 0.12,
            chain: 0.1,
            rich: 0.3,
            extra_impl: 0.0,
            n_pol: 16,
            dir: "10-large-sparse",
            name: "Large Sparse Graph",
            descr: "Very large mostly-behavior graph with sparse cross-links.",
        }),
    ]
}
