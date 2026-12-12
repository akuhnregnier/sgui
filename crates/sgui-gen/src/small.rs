//! Hand-written graphs 01-04 (port of tools/small.js).
use crate::kit::*;
use crate::vocab::*;
use crate::Graph;
use serde_json::json;

fn graph(dir: &'static str, title: &'static str, description: &'static str, g: G) -> Graph {
    Graph {
        dir,
        title,
        description,
        root: None,
        g,
    }
}

type BRow = (
    usize,
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

/// Adds behaviors `F-NN` to feature `f`: contains, implements, depends_on.
fn behaviors(g: &mut G, f: &str, rows: &[BRow]) {
    for (n, t, e, imp, d) in rows {
        let id = format!("{f}-{n:02}");
        g.add(beh(&id, t, e, &[]));
        g.link(f, "contains", [&id]);
        g.link(&id, "implements", imp.iter());
        g.link(&id, "depends_on", d.iter());
    }
}

fn todo() -> Graph {
    let mut g = G::new();
    g.add(grp(
        "feature",
        "TODO",
        "Todo List",
        "A single-user todo list: add, complete, edit, delete and filter items.",
    ));
    for (id, t, e, c, d) in TODO_ROWS {
        g.add(beh(id, t, e, c));
        g.link("TODO", "contains", [id]);
        g.link(id, "depends_on", d.iter());
    }
    graph(
        "01-todo",
        "Todo List",
        "Tiny single-feature todo app made of behaviors only.",
        g,
    )
}

fn auth() -> Graph {
    let mut g = G::new();
    g.add(grp(
        "feature",
        "AUTH",
        "User Authentication",
        "Sign-up, login, session and password recovery for end users.",
    ));
    for (id, t, e, c, d) in AUTH_ROWS {
        g.add(beh(id, t, e, c));
        g.link("AUTH", "contains", [id]);
        g.link(id, "depends_on", d.iter());
        g.link(id, "implements", ["DOM-USER-01"]);
    }
    g.add(con("domain", "DOM-USER-01", "User Account", "A user account is identified by a unique, case-insensitively compared email address and carries a verification state and a password hash.",
        o().c(&["Email uniqueness is enforced by a database unique index", "An unverified account cannot log in"]).v(vs(&[r#"psql -c "\d users" | grep -q users_email_key"#]))));
    g.add(con(
        "decision",
        "DEC-AUTH-01",
        "Bcrypt Password Hashing",
        "Passwords are hashed with bcrypt at cost 12.",
        o().cat("stack")
            .v(vs(&["grep -q bcrypt package.json"]))
            .why("Bcrypt was the default in the chosen web framework when the project started."),
    ));
    g.add(con(
        "decision",
        "DEC-AUTH-02",
        "Server-Side Sessions",
        "Sessions are stored server-side in Redis and referenced by an opaque cookie; no JWTs are issued to browsers.",
        o().cat("pattern")
            .c(&["Session ids are 128-bit random values"])
            .v(vs(&["npm test -- --grep DEC-AUTH-02"]))
            .why("Server-side sessions allow immediate revocation on password reset and lockout."),
    ));
    g.add(con(
        "decision",
        "DEC-AUTH-03",
        "Argon2id Password Hashing",
        "Passwords are hashed with argon2id (memory 64 MiB, 3 iterations), replacing bcrypt.",
        o().cat("stack")
            .v(vs(&["grep -q argon2 package.json"]))
            .why("Argon2id resists GPU cracking better and is the current OWASP first choice."),
    ));
    g.add(con(
        "policy",
        "POL-AUTH-RATE-01",
        "Auth Endpoint Rate Limiting",
        "Every unauthenticated auth endpoint is limited to 20 requests per minute per IP address.",
        o().sev("hard")
            .c(&["Exceeding the limit returns HTTP 429 with a Retry-After header"])
            .v(vcmd("npm run test:ratelimit")),
    ));
    g.link("DEC-AUTH-03", "supersedes", ["DEC-AUTH-01"]);
    g.link("DEC-AUTH-03", "constrains", ["AUTH-01", "AUTH-03", "AUTH-09"]);
    g.link("DEC-AUTH-01", "constrains", ["AUTH-01"]);
    g.link("DEC-AUTH-02", "constrains", ["AUTH-03", "AUTH-06", "AUTH-07"]);
    g.link("POL-AUTH-RATE-01", "constrains", ["AUTH"]);
    g.link("AUTH-03", "depends_on", ["DEC-AUTH-02"]);
    graph(
        "02-auth",
        "User Authentication",
        "One feature with nine behaviors, a domain concept, decisions with a supersedes link and a rate-limit policy.",
        g,
    )
}

fn layered() -> Graph {
    let mut g = G::new();
    for (id, t, d) in [
        (
            "PLATFORM",
            "Core Platform",
            "Shared runtime, gateway and security baseline.",
        ),
        (
            "DATA",
            "Data Layer",
            "Persistence and storage conventions shared by all features.",
        ),
        ("UI-KIT", "UI Kit", "Shared visual language and component conventions."),
    ] {
        g.add(grp("layer", id, t, d));
    }
    for (id, t, d) in [
        ("ACCOUNTS", "Accounts", "Registration, login and profile of cooks."),
        ("RECIPES", "Recipes", "Create, organise and view recipes."),
        ("SEARCH", "Recipe Search", "Find recipes by text, tag and ingredient."),
        ("SHOPPING", "Shopping Lists", "Turn recipes into shopping lists."),
        ("SHARING", "Sharing", "Share recipes and collections with other people."),
    ] {
        g.add(grp("feature", id, t, d));
    }
    let dec = |g: &mut G, id: &str, t: &str, cat: &str, st: &str, why: &str, c: &[&str]| {
        g.add(con(
            "decision",
            id,
            t,
            st,
            o().cat(cat).why(why).c(c).v(vs(&[&format!("npm test -- --grep {id}")])),
        ));
    };
    dec(&mut g, "DEC-PLAT-01", "Modular Monolith", "architecture", "The backend is a single deployable with one module per feature; modules talk only through exported interfaces.", "One team, one deploy unit keeps operations cheap while boundaries stay explicit.", &["Cross-module imports outside index files fail lint"]);
    dec(
        &mut g,
        "DEC-DATA-01",
        "SQLite With WAL",
        "stack",
        "All persistent data lives in a single SQLite database in WAL mode.",
        "The expected load is far below SQLite limits and backups become a file copy.",
        &["Foreign keys are enabled on every connection"],
    );
    dec(
        &mut g,
        "DEC-UI-01",
        "Server-Rendered HTML Plus Islands",
        "interface",
        "Pages are server-rendered; interactive widgets hydrate as small islands over JSON endpoints.",
        "Recipe pages must be fast on low-end phones in kitchens.",
        &[],
    );
    g.add(con(
        "foundation",
        "FND-REPO-01",
        "Repository Scaffolding",
        "The repository has src/, tests/ and a package.json with lint, test and build scripts.",
        o().v(vs(&["test -d src", "test -d tests", "grep -q '\"test\"' package.json"]))
            .why("Agents need a stable layout to place generated code."),
    ));
    g.add(con(
        "foundation",
        "FND-DB-01",
        "Migration Tooling",
        "A migrations/ directory holds ordered SQL files applied by `npm run migrate`.",
        o().v(vs(&["test -d migrations", "npm run migrate -- --dry-run"])),
    ));
    g.add(con(
        "policy",
        "POL-SEC-01",
        "Security Headers Baseline",
        "All HTML responses carry CSP, HSTS and frame-ancestors headers.",
        o().sev("hard")
            .c(&["Violations block release"])
            .v(vcmd("npm run test:headers")),
    ));
    g.add(con(
        "policy",
        "POL-PERF-01",
        "Recipe Page Budget",
        "Recipe pages reach Largest Contentful Paint within 2.5 seconds on a throttled 4G connection.",
        o().sev("soft").v(vcmd(
            "npx lighthouse --preset=perf --assert-lcp=2500 http://localhost:3000/recipes/1",
        )),
    ));
    g.add(con("domain", "DOM-RECIPE-01", "Recipe", "A recipe has a title, ordered steps, a list of ingredient lines with quantity and unit, a yield and zero or more tags.", o().c(&["Quantities are stored as exact fractions, not floats"])));
    g.add(con(
        "domain",
        "DOM-LIST-01",
        "Shopping List",
        "A shopping list is an ordered set of items, each with a name, aggregated quantity and a checked flag.",
        o().c(&["Items with equal name and unit are merged"]),
    ));
    g.add(con(
        "design_token",
        "DT-KITCHEN-01",
        "Kitchen Palette",
        "Primary is warm tomato (#c8452d), surface is cream (#fbf6ee), text is charcoal (#2b2623).",
        o().c(&["Text/background contrast is at least 4.5:1"])
            .v(vobs("Contrast checker passes for all palette pairs")),
    ));
    g.add(con("api_contract", "API-RECIPES-01", "Recipes REST API", "GET /api/recipes returns a paginated list; POST /api/recipes creates one and returns 201 with the stored recipe.",
        o().c(&["Page size defaults to 20 and is capped at 100"]).v(json!([{ "kind": "http", "method": "GET", "url": "http://localhost:3000/api/recipes", "expectStatus": 200 }]))));
    behaviors(&mut g, "ACCOUNTS", L3_ACCOUNTS);
    behaviors(&mut g, "RECIPES", L3_RECIPES);
    behaviors(&mut g, "SEARCH", L3_SEARCH);
    behaviors(&mut g, "SHOPPING", L3_SHOPPING);
    behaviors(&mut g, "SHARING", L3_SHARING);
    // layers contain shared governance nodes
    g.link("PLATFORM", "contains", ["DEC-PLAT-01", "POL-SEC-01", "FND-REPO-01"]);
    g.link("DATA", "contains", ["DEC-DATA-01", "FND-DB-01"]);
    g.link("UI-KIT", "contains", ["DEC-UI-01", "DT-KITCHEN-01"]);
    g.link("DATA", "depends_on", ["FND-DB-01", "FND-REPO-01"]);
    g.link("PLATFORM", "depends_on", ["FND-REPO-01"]);
    g.link("UI-KIT", "depends_on", ["PLATFORM"]);
    g.link("FND-DB-01", "depends_on", ["DEC-DATA-01"]);
    g.link("FND-REPO-01", "depends_on", ["DEC-PLAT-01"]);
    g.link("DEC-PLAT-01", "constrains", ["PLATFORM"]);
    g.link("DEC-DATA-01", "constrains", ["DATA"]);
    g.link("DEC-UI-01", "constrains", ["UI-KIT"]);
    g.link("POL-SEC-01", "constrains", ["PLATFORM"]);
    g.link("POL-PERF-01", "constrains", ["RECIPES"]);
    for f in ["ACCOUNTS", "RECIPES", "SEARCH", "SHOPPING", "SHARING"] {
        g.link(f, "depends_on", ["PLATFORM"]);
    }
    g.link("RECIPES", "depends_on", ["DATA", "UI-KIT"]);
    g.link("SEARCH", "depends_on", ["RECIPES"]);
    g.link("SHOPPING", "depends_on", ["RECIPES"]);
    g.link("SHARING", "depends_on", ["RECIPES"]);
    for b in ["RECIPES-01", "RECIPES-02", "RECIPES-03"] {
        g.link(b, "implements", ["DOM-RECIPE-01"]);
    }
    for b in ["SHOPPING-01", "SHOPPING-02", "SHOPPING-03"] {
        g.link(b, "implements", ["DOM-LIST-01"]);
    }
    g.link("RECIPES-01", "implements", ["API-RECIPES-01"]);
    g.link("API-RECIPES-01", "depends_on", ["DOM-RECIPE-01"]);
    g.link("DT-KITCHEN-01", "constrains", ["RECIPES-02"]);
    g.link("RECIPES-02", "verified_by", ["POL-PERF-01"]);
    // multi-level propagation: COOKBOOK > RECIPES > IMPORT > IMPORT-0N; policies on groups reach every descendant
    g.add(grp(
        "feature",
        "COOKBOOK",
        "Cookbook Experience",
        "Everything a cook sees around recipes: browsing, searching, shopping and sharing.",
    ));
    g.add(grp(
        "feature",
        "IMPORT",
        "Recipe Import",
        "Bring recipes in from web pages and files.",
    ));
    behaviors(&mut g, "IMPORT", L3_IMPORT);
    g.link("RECIPES", "contains", ["IMPORT"]);
    g.link("COOKBOOK", "contains", ["RECIPES", "SEARCH", "SHOPPING", "SHARING"]);
    g.add(con(
        "policy",
        "POL-A11Y-01",
        "Accessible By Default",
        "Every screen in the cookbook experience meets WCAG 2.1 AA and is fully keyboard operable.",
        o().sev("hard")
            .c(&["Axe reports no serious violations"])
            .v(vcmd("npx playwright test --grep a11y")),
    ));
    g.add(con(
        "policy",
        "POL-PRIV-01",
        "Private By Default",
        "Recipes are visible to their owner only until the owner explicitly shares them.",
        o().sev("hard").v(vcmd("npm run test:privacy")),
    ));
    g.link("POL-A11Y-01", "constrains", ["COOKBOOK"]);
    g.link("POL-PRIV-01", "constrains", ["SHARING", "RECIPES"]);
    g.link("DT-KITCHEN-01", "constrains", ["UI-KIT"]);
    // multi-parent union: IMPORT is contained by RECIPES and SHARING (importing a shared recipe link)
    g.link("SHARING", "contains", ["IMPORT"]);
    // layer constrainer attached to a node INSIDE a layer (reaches dependants through the layer closure)
    g.add(con(
        "policy",
        "POL-DATA-01",
        "Tenant-Scoped Queries",
        "Every query against the recipe database is scoped to the owning cook.",
        o().sev("hard").v(vcmd("npm run test:scoping")),
    ));
    g.link("POL-DATA-01", "constrains", ["FND-DB-01"]);
    g.link("DATA", "contains", ["POL-DATA-01"]);
    graph(
        "03-layered-webapp",
        "Recipe Box (layered web app)",
        "Layers (platform, data, UI kit) and five features with behaviors, decisions, policies and domain nodes.",
        g,
    )
}

fn decisions() -> Graph {
    let mut g = G::new();
    g.add(grp(
        "layer",
        "GOVERNANCE",
        "Governance",
        "Organisation-wide rules every service inherits.",
    ));
    g.add(grp(
        "feature",
        "LEDGER",
        "Double-Entry Ledger",
        "Append-only ledger of balanced journal entries.",
    ));
    g.add(grp(
        "feature",
        "INGEST",
        "Transaction Ingestion",
        "Import of bank and card transactions into the ledger.",
    ));
    g.add(grp(
        "feature",
        "REPORTING",
        "Financial Reporting",
        "Statements and exports derived from the ledger.",
    ));
    let pre = |p: &str, a: &[&str]| a.iter().map(|s| format!("{p}{s}")).collect::<Vec<_>>();
    for (k, t, cat, st, why, cons, sup, dep) in DEC4 {
        let id = format!("DEC-{k}");
        g.add(con("decision", &id, t, st, o().cat(cat).why(why)));
        g.link(&id, "constrains", cons.iter());
        g.link(&id, "supersedes", pre("DEC-", sup));
        g.link(&id, "depends_on", pre("DEC-", dep));
    }
    // alternatives recorded on a few decisions
    let alt = |g: &mut G, id: &str, title: &str, reason: &str| {
        g.get_mut(id).unwrap()["metadata"].as_object_mut().unwrap().insert(
            "rejected_alternatives".into(),
            json!([{ "title": title, "reason": reason }]),
        );
    };
    alt(
        &mut g,
        "DEC-EVENT-03",
        "RabbitMQ",
        "No per-key ordering guarantee across consumers without sharding.",
    );
    alt(
        &mut g,
        "DEC-ARCH-01",
        "Modular monolith",
        "Release coupling blocked the ingestion team from shipping weekly.",
    );
    for (k, t, sev, st, c) in POL4 {
        let id = format!("POL-{k}");
        g.add(con("policy", &id, t, st, o().sev(sev).v(vpol(&id))));
        g.link(&id, "constrains", c.iter());
    }
    g.link("POL-DEP-01", "constrains", ["GOVERNANCE"]);
    g.link("POL-LOG-01", "constrains", ["GOVERNANCE"]);
    g.link("GOVERNANCE", "contains", ["POL-DEP-01", "POL-LOG-01", "FND-GOV-01"]);
    for (k, t, st, v, d) in FND4 {
        let id = format!("FND-{k}");
        g.add(con("foundation", &id, t, st, o().v(vs(v))));
        g.link(&id, "depends_on", d.iter());
    }
    g.link("GOVERNANCE", "depends_on", ["FND-GOV-02"]);
    for (k, t, st) in DOM4 {
        g.add(con("domain", &format!("DOM-{k}"), t, st, o()));
    }
    behaviors(&mut g, "LEDGER", L4_LEDGER);
    behaviors(&mut g, "INGEST", L4_INGEST);
    behaviors(&mut g, "REPORTING", L4_REPORTING);
    g.link("LEDGER", "depends_on", ["GOVERNANCE"]);
    g.link("INGEST", "depends_on", ["GOVERNANCE", "LEDGER"]);
    g.link("REPORTING", "depends_on", ["GOVERNANCE", "LEDGER"]);
    g.link("POL-PCI-01", "verified_by", ["DEC-SEC-01"]);
    // multi-level propagation: LEDGER-PLATFORM > REPORTING > REPORT-EXPORT > REPORT-EXPORT-0N
    g.add(grp(
        "feature",
        "LEDGER-PLATFORM",
        "Ledger Platform",
        "The whole financial system: ledger, ingestion and reporting.",
    ));
    g.add(grp(
        "feature",
        "REPORT-EXPORT",
        "Report Export",
        "Delivering reports as files to auditors and tax advisors.",
    ));
    behaviors(&mut g, "REPORT-EXPORT", L4_REPORT_EXPORT);
    g.link("REPORTING", "contains", ["REPORT-EXPORT"]);
    g.link("LEDGER-PLATFORM", "contains", ["LEDGER", "INGEST", "REPORTING"]);
    g.add(con(
        "policy",
        "POL-SOX-01",
        "Segregation Of Duties",
        "No single user may both create and approve the same financial record or export.",
        o().sev("hard")
            .c(&["Approval attempts by the creator are rejected and audited"])
            .v(vpol("POL-SOX-01")),
    ));
    g.link("POL-SOX-01", "constrains", ["LEDGER-PLATFORM"]);
    // multi-parent union: a second parent for REPORT-EXPORT-02 (signed PDFs are also a ledger concern)
    g.link("LEDGER", "contains", ["REPORT-EXPORT-02"]);
    // layer propagation with supersedes pruning: POL-LOG-02 replaces POL-LOG-01 for everything that depends on GOVERNANCE
    g.add(con(
        "policy",
        "POL-LOG-02",
        "Structured Logs Only",
        "Services emit structured JSON logs with a correlation id and no secrets.",
        o().sev("hard").v(vpol("POL-LOG-02")),
    ));
    g.link("POL-LOG-02", "constrains", ["GOVERNANCE"]);
    g.link("POL-LOG-02", "supersedes", ["POL-LOG-01"]);
    g.link("GOVERNANCE", "contains", ["POL-LOG-02"]);
    graph(
        "04-decision-heavy",
        "Ledger Platform Architecture",
        "Decision-dense architecture graph: supersedes chains, categories, policies, foundations and few behaviors.",
        g,
    )
}

pub fn graphs() -> Vec<Graph> {
    vec![todo(), auth(), layered(), decisions()]
}
