use serde_json::Value;
use sgui_core::nl_filter::*;
use sgui_core::*;

fn example(name: &str) -> Graph {
    let p = format!("{}/../../web/example-graphs/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    load(&v, &Mapping::specgraph()).unwrap()
}
fn g3() -> Graph {
    example("03-layered-webapp")
}
fn errs(g: &Graph, j: &str) -> String {
    validate(g, j).expect_err(j).join(" | ")
}

#[test]
fn extract_json_handles_fences_prose_and_braces_in_strings() {
    assert_eq!(extract_json("{\"op\":\"all\"}").unwrap(), "{\"op\":\"all\"}");
    assert_eq!(
        extract_json("Sure! Here you go:\n```json\n{\"op\":\"all\"}\n```\nHope it helps").unwrap(),
        "{\"op\":\"all\"}"
    );
    let s = "```\n{\"op\":\"search\",\"text\":\"a } b { c\"}\n```";
    assert_eq!(extract_json(s).unwrap(), "{\"op\":\"search\",\"text\":\"a } b { c\"}");
    // first balanced valid object wins; broken leading brace is skipped
    assert_eq!(
        extract_json("{oops} then {\"op\":\"all\"}").unwrap(),
        "{\"op\":\"all\"}"
    );
    assert!(extract_json("no json here").is_none());
    // slightly broken brackets are repaired, truncated output is closed
    assert_eq!(
        extract_json(r#"{"op":"and","args":[{"op":"group","id":"T"]}}"#).unwrap(),
        r#"{"op":"and","args":[{"op":"group","id":"T"}]}"#
    );
    assert_eq!(extract_json("{\"op\":\"all\"").unwrap(), "{\"op\":\"all\"}");
    // never return a nested fragment of an unparseable object
    assert!(extract_json(r#"{"op":"and","args":[{"op":"all"},}"#).is_none());
}

#[test]
fn prompt_is_built_from_the_graph_and_the_dsl() {
    let g = g3();
    let p = system_prompt_for(&g, "");
    for t in g.node_types().iter().chain(g.edge_types().iter()) {
        assert!(p.contains(t.as_str()), "missing {t}");
    }
    // real ids and titles
    assert!(p.contains("POL-SEC-01 \"Security Headers Baseline\""));
    // every DSL op (read from the enum via serde) is documented
    for op in [
        "all",
        "type",
        "text",
        "edge_type",
        "neighbourhood",
        "reach",
        "group",
        "search",
        "path",
        "constrained_by",
        "has_constraints",
        "and",
        "or",
        "not",
    ] {
        assert!(p.contains(&format!("{{\"op\":\"{op}\"")), "op {op} missing from prompt");
    }
    assert!(
        p.contains("\"direction\":\"out\"") && p.contains("\"max_len\":6"),
        "defaults come from the enum"
    );
    assert!(p.matches("\nRequest: ").count() >= 8);
    // every worked example is itself a valid filter for this graph, for each example graph
    for name in ["01-todo", "03-layered-webapp", "04-decision-heavy", "08-product-suite"] {
        let g = example(name);
        let p = system_prompt_for(&g, "");
        for line in p.lines().filter_map(|l| l.strip_prefix("Filter: ")) {
            let f = validate(&g, line).unwrap_or_else(|e| panic!("{name}: example {line} invalid: {e:?}"));
            assert!(
                f.eval(&g).iter().any(|b| *b) || line.contains("has_constraints"),
                "{name}: {line} matches nothing"
            );
        }
        assert_eq!(
            p.contains("\"op\":\"constrained_by\""),
            has_constraint_support(&g),
            "{name}"
        );
    }
    // query-specific part lists the mentioned nodes
    let p = system_prompt_for(&g, "what does Log In depend on");
    assert!(p.contains("Nodes the request mentions") && p.contains("- ACCOUNTS-02 \"Log In\""));
}

#[test]
fn validate_accepts_and_normalises() {
    let g = g3();
    // constrained_by a node TYPE = any node of that type
    let f = validate(&g, r#"{"op":"constrained_by","id":"policies"}"#).unwrap();
    let Filter::Or { args } = &f else { panic!("{f:?}") };
    assert_eq!(args.len(), 5);
    assert_eq!(
        args[0],
        Filter::ConstrainedBy {
            id: "POL-SEC-01".into()
        }
    );
    let f = validate(&g, r#"{"op":"type","types":"Policies"}"#).unwrap();
    assert_eq!(
        f,
        Filter::Type {
            types: vec!["policy".into()]
        }
    );
    // title or wrong-case id -> id
    let f = validate(&g, r#"{"op":"neighbourhood","id":"Log In","depth":1}"#).unwrap();
    assert_eq!(
        f,
        Filter::Neighbourhood {
            id: "ACCOUNTS-02".into(),
            depth: 1
        }
    );
    assert!(validate(&g, r#"{"op":"group","id":"accounts"}"#).is_ok());
    assert!(validate(&g, r#"{"op":"not","arg":{"op":"has_constraints"}}"#).is_ok());
}

#[test]
fn validate_messages_are_actionable() {
    let g = g3();
    let e = errs(&g, r#"{"op":"filter","types":["x"]}"#);
    assert!(
        e.contains("unknown op 'filter'") && e.contains("neighbourhood") && e.contains("constrained_by"),
        "{e}"
    );
    let e = errs(&g, r#"{"types":["policy"]}"#);
    assert!(e.contains("missing \"op\""), "{e}");
    let e = errs(&g, r#"{"op":"type","types":["rule"]}"#);
    assert!(
        e.contains("unknown node type 'rule'") && e.contains("policy") && e.contains("behavior"),
        "{e}"
    );
    let e = errs(&g, r#"{"op":"type","types":["depends_on"]}"#);
    assert!(e.contains("EDGE type") && e.contains("edge_type"), "{e}");
    let e = errs(&g, r#"{"op":"edge_type","types":["policy"]}"#);
    assert!(e.contains("NODE type"), "{e}");
    // a type where a node id is needed: say so and list the ids
    let e = errs(&g, r#"{"op":"neighbourhood","id":"policy","depth":1}"#);
    assert!(e.contains("node TYPE") && e.contains("POL-SEC-01"), "{e}");
    // fuzzy ids
    let e = errs(&g, r#"{"op":"neighbourhood","id":"ACCOUNTS-20","depth":1}"#);
    assert!(
        e.contains("unknown node id 'ACCOUNTS-20'") && e.contains("ACCOUNTS-02"),
        "{e}"
    );
    let e = errs(&g, r#"{"op":"neighbourhood","id":"zzzzzzzzzzzz","depth":1}"#);
    assert!(e.contains("no similar ids"), "{e}");
    // arg names / shapes
    let e = errs(&g, r#"{"op":"neighbourhood","node":"ACCOUNTS-02","depth":1}"#);
    assert!(
        e.contains("unknown field 'node'") && e.contains("missing required field 'id'") && e.contains("id (required)"),
        "{e}"
    );
    let e = errs(&g, r#"{"op":"neighbourhood","id":"ACCOUNTS-02","depth":"2"}"#);
    assert!(e.contains("non-negative integer"), "{e}");
    let e = errs(&g, r#"{"op":"and","args":[]}"#);
    assert!(e.contains("non-empty array"), "{e}");
    let e = errs(&g, r#"{"op":"or","args":[{"op":"type","types":["nope"]}]}"#);
    assert!(e.starts_with("or.args[0]") || e.contains("args[0]"), "{e}");
    let e = errs(&g, r#"{"op":"reach","id":"PLATFORM","direction":"up"}"#);
    assert!(e.contains("\"out\""), "{e}");
    let e = errs(&g, r#"{"op":"search","text":"  "}"#);
    assert!(e.contains("non-empty"), "{e}");
    let e = errs(&g, "[1]");
    assert!(e.contains("JSON object"), "{e}");
    assert!(errs(&g, "{nope").contains("not valid JSON"));
    // several problems are reported together
    let e = validate(
        &g,
        r#"{"op":"and","args":[{"op":"type","types":["x"]},{"op":"group","id":"nope-nope"}]}"#,
    )
    .unwrap_err();
    assert_eq!(e.len(), 2, "{e:?}");
}

#[test]
fn constraint_ops_rejected_when_graph_has_none() {
    let g = example("01-todo");
    assert!(!has_constraint_support(&g));
    let e = errs(&g, r#"{"op":"has_constraints"}"#);
    assert!(e.contains("no constraints"), "{e}");
    assert!(!system_prompt_for(&g, "").contains("constrained_by"));
}

fn scripted(replies: &[&str]) -> impl FnMut(&str, &[Msg]) -> Result<String, String> {
    let mut it = replies.iter().map(|s| s.to_string()).collect::<Vec<_>>().into_iter();
    move |_, _| it.next().ok_or_else(|| "script exhausted".into())
}

#[test]
fn resolve_first_try_with_fences() {
    let g = g3();
    let r = resolve(
        &g,
        scripted(&["```json\n{\"op\":\"type\",\"types\":[\"policy\"]}\n```"]),
        "policies",
        2,
    )
    .unwrap();
    assert_eq!(
        (r.attempts, r.json.as_str()),
        (1, "{\"op\":\"type\",\"types\":[\"policy\"]}")
    );
}

#[test]
fn resolve_repairs_with_exact_errors_and_conversation() {
    let g = g3();
    let seen = std::cell::RefCell::new(vec![]);
    let mut replies = vec![
        r#"{"op":"constrained_by","id":"POL-SEC-9"}"#.to_string(),
        "no idea".to_string(),
        r#"{"op":"or","args":[{"op":"constrained_by","id":"POL-SEC-01"}]}"#.to_string(),
    ]
    .into_iter();
    let r = resolve(
        &g,
        |system, msgs| {
            assert!(system.contains("# Filter DSL"));
            seen.borrow_mut().push(msgs.to_vec());
            Ok(replies.next().unwrap())
        },
        "what do policies constrain",
        2,
    )
    .unwrap();
    assert_eq!(r.attempts, 3);
    let seen = seen.into_inner();
    assert_eq!(seen.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 3, 5]);
    let m = &seen[1];
    assert_eq!(
        (m[0].role, m[1].role, m[2].role),
        (Role::User, Role::Assistant, Role::User)
    );
    assert_eq!(m[1].content, r#"{"op":"constrained_by","id":"POL-SEC-9"}"#);
    assert!(m[2].content.contains("Did you mean: POL-SEC-01") && m[2].content.contains("corrected JSON"));
    assert!(seen[2][4].content.contains("no JSON object"));
}

#[test]
fn resolve_gives_up_and_surfaces_transport_errors() {
    let g = g3();
    let f = resolve(&g, scripted(&["{\"op\":\"bogus\"}"; 3]), "x", 2).unwrap_err();
    assert_eq!(f.attempts, 3);
    assert!(f.errors[0].contains("unknown op") && f.reply.contains("bogus"));
    let f = resolve(&g, scripted(&["{\"op\":\"bogus\"}"; 3]), "x", 0).unwrap_err();
    assert_eq!(f.attempts, 1);
    let f = resolve(&g, |_, _| Err("provider unreachable".into()), "x", 2).unwrap_err();
    assert_eq!(
        (f.attempts, f.errors[0].as_str(), f.reply.as_str()),
        (1, "provider unreachable", "")
    );
}

#[test]
fn omissions_flag_ignored_nodes_and_plural_types() {
    let g = g3();
    let f = |j: &str| validate(&g, j).unwrap();
    let o = omissions(
        &g,
        "behaviors that belong to the Accounts feature",
        &f(r#"{"op":"type","types":["behavior"]}"#),
    );
    assert_eq!(o.len(), 1);
    assert!(o[0].contains("ACCOUNTS"), "{o:?}");
    let o = omissions(
        &g,
        "design tokens and API contracts",
        &f(r#"{"op":"type","types":["design_token"]}"#),
    );
    assert!(o.len() == 1 && o[0].contains("api_contract"), "{o:?}");
    let ok = f(r#"{"op":"and","args":[{"op":"type","types":["behavior"]},{"op":"group","id":"ACCOUNTS"}]}"#);
    assert!(omissions(&g, "behaviors that belong to the Accounts feature", &ok).is_empty());
    let o = omissions(
        &g,
        "only what directly depends on Log In",
        &f(r#"{"op":"reach","id":"ACCOUNTS-02","edge_types":["depends_on"],"direction":"in"}"#),
    );
    assert!(o.iter().any(|m| m.contains("`depth` to 1")), "{o:?}");
    // soft problems trigger a repair but never fail the resolve
    let mut calls = 0;
    let r = resolve(
        &g,
        |_, _| {
            calls += 1;
            Ok(r#"{"op":"type","types":["behavior"]}"#.to_string())
        },
        "behaviors of Accounts",
        1,
    )
    .unwrap();
    assert_eq!((r.attempts, calls), (2, 2));
}

/// `SGUI_PRINT_PROMPT=<example graph> SGUI_PRINT_QUERY=<request> cargo test --test nl_filter dump_prompt -- --nocapture`
#[test]
fn dump_prompt() {
    if let Ok(n) = std::env::var("SGUI_PRINT_PROMPT") {
        let q = std::env::var("SGUI_PRINT_QUERY").unwrap_or_default();
        std::fs::write(
            std::env::temp_dir().join("sgui-prompt.txt"),
            system_prompt_for(&example(&n), &q),
        )
        .unwrap();
    }
}
