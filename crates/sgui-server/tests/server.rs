use axum::{extract::State, http::HeaderMap, routing::post, Json, Router};
use serde_json::{json, Value};
use sgui_server::{config::Paths, router};
use std::sync::{Arc, Mutex};

type Seen = Arc<Mutex<Vec<(String, HeaderMap, Value)>>>;

async fn spawn(app: Router) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

/// Fake provider speaking both wire formats; records what it received.
async fn fake() -> (String, Seen) {
    let seen: Seen = Default::default();
    let rec = |path: &'static str| {
        move |State(s): State<Seen>, h: HeaderMap, Json(b): Json<Value>| async move {
            s.lock().unwrap().push((path.into(), h, b));
            Json(match path {
                "openai" => json!({"choices":[{"message":{"content":"openai-reply"}}]}),
                _ => json!({"content":[{"type":"text","text":"anthropic-reply"}]}),
            })
        }
    };
    let app = Router::new()
        .route("/v1/chat/completions", post(rec("openai")))
        .route("/v1/messages", post(rec("anthropic")))
        .with_state(seen.clone());
    (spawn(app).await, seen)
}

struct Env {
    url: String,
    paths: Paths,
    _tmp: std::path::PathBuf,
}

async fn server(name: &str) -> Env {
    let tmp = std::env::temp_dir().join(format!("sgui-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let paths = Paths {
        global: tmp.join("g/config.toml"),
        project: tmp.join("p/.sgui/config.toml"),
    };
    let url = spawn(router(paths.clone(), tmp.clone())).await;
    Env { url, paths, _tmp: tmp }
}

async fn put(e: &Env, scope: &str, values: Value) -> Value {
    let r = reqwest::Client::new()
        .put(format!("{}/api/config", e.url))
        .json(&json!({"scope": scope, "values": values}))
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success());
    r.json().await.unwrap()
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["settings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == key)
        .unwrap_or(&Value::Null)
}

#[tokio::test]
async fn project_overrides_global_overrides_default() {
    let e = server("merge").await;
    let v = put(&e, "global", json!({"params.link_distance": 90, "theme": "dark"})).await;
    assert_eq!(get(&v, "params.link_distance")["origin"], "global");
    assert_eq!(get(&v, "params.charge")["origin"], "default");
    let v = put(&e, "project", json!({"theme": "light"})).await;
    assert_eq!(
        (get(&v, "theme")["value"].clone(), get(&v, "theme")["origin"].clone()),
        (json!("light"), json!("project"))
    );
    assert_eq!(get(&v, "params.link_distance")["value"], 90);
    // persisted as nested TOML, and removable with null
    let text = std::fs::read_to_string(&e.paths.global).unwrap();
    assert!(text.contains("[params]") && text.contains("link_distance"), "{text}");
    let v = put(&e, "project", json!({"theme": null})).await;
    assert_eq!(get(&v, "theme")["origin"], "global");
}

#[tokio::test]
async fn secrets_are_masked_and_mask_is_not_saved() {
    let e = server("mask").await;
    let v = put(&e, "global", json!({"llm.api_key": "sk-secret-1234567890"})).await;
    let shown = get(&v, "llm.api_key")["value"].as_str().unwrap().to_owned();
    assert_eq!(shown, "****7890");
    assert!(!v.to_string().contains("secret"));
    put(&e, "global", json!({"llm.api_key": shown})).await; // UI echoing the mask back
    assert!(std::fs::read_to_string(&e.paths.global)
        .unwrap()
        .contains("sk-secret-1234567890"));
}

async fn ask(e: &Env) -> (u16, Value) {
    let r = reqwest::Client::new()
        .post(format!("{}/api/llm", e.url))
        .json(&json!({"system": "sys", "user": "usr"}))
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap())
}

#[tokio::test]
async fn openai_compatible_provider() {
    let (fake_url, seen) = fake().await;
    let e = server("openai").await;
    put(&e, "project", json!({"llm.provider": "ollama", "llm.base_url": format!("{fake_url}/v1"), "llm.model": "m1", "llm.api_key": "k-open"})).await;
    let (code, v) = ask(&e).await;
    assert_eq!((code, v["text"].as_str()), (200, Some("openai-reply")));
    let (path, h, body) = seen.lock().unwrap()[0].clone();
    assert_eq!(path, "openai");
    assert_eq!(h["authorization"], "Bearer k-open");
    assert_eq!(
        (
            body["model"].clone(),
            body["messages"][0]["content"].clone(),
            body["messages"][1]["content"].clone()
        ),
        (json!("m1"), json!("sys"), json!("usr"))
    );
}

#[tokio::test]
async fn anthropic_provider_and_user_defined() {
    let (fake_url, seen) = fake().await;
    let e = server("anthropic").await;
    put(
        &e,
        "global",
        json!({"llm.provider": "anthropic", "llm.base_url": fake_url, "llm.api_key": "k-anth"}),
    )
    .await;
    assert_eq!(ask(&e).await.1["text"], "anthropic-reply");
    {
        let (path, h, body) = seen.lock().unwrap()[0].clone();
        assert_eq!(path, "anthropic");
        assert_eq!(h["x-api-key"], "k-anth");
        assert!(h.contains_key("anthropic-version"));
        assert_eq!(
            (body["system"].clone(), body["messages"][0]["content"].clone()),
            (json!("sys"), json!("usr"))
        );
    }
    // user-defined provider from the config file, key via env var
    std::env::set_var("SGUI_TEST_KEY", "k-env");
    put(
        &e,
        "project",
        json!({"llm.provider": "mine", "llm.api_key": null, "llm.base_url": null,
        "providers.mine.kind": "openai", "providers.mine.base_url": format!("{fake_url}/v1"),
        "providers.mine.model": "mm", "providers.mine.api_key_env": "SGUI_TEST_KEY"}),
    )
    .await;
    put(&e, "global", json!({"llm.api_key": null, "llm.base_url": null})).await;
    assert_eq!(ask(&e).await.1["text"], "openai-reply");
    assert_eq!(seen.lock().unwrap()[1].1["authorization"], "Bearer k-env");
}

#[tokio::test]
async fn multi_turn_messages_are_forwarded() {
    let (fake_url, seen) = fake().await;
    let e = server("messages").await;
    put(
        &e,
        "project",
        json!({"llm.provider": "ollama", "llm.base_url": format!("{fake_url}/v1"), "llm.model": "m1"}),
    )
    .await;
    let msgs =
        json!([{"role":"user","content":"q"},{"role":"assistant","content":"a"},{"role":"user","content":"fix"}]);
    let r: Value = reqwest::Client::new()
        .post(format!("{}/api/llm", e.url))
        .json(&json!({"system": "sys", "messages": msgs}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(r["text"], "openai-reply");
    let body = seen.lock().unwrap()[0].2.clone();
    assert_eq!(
        body["messages"],
        json!([{"role":"system","content":"sys"}, msgs[0], msgs[1], msgs[2]])
    );
}

#[tokio::test]
async fn unknown_provider_is_a_clean_error() {
    let e = server("unknown").await;
    put(&e, "project", json!({"llm.provider": "nope"})).await;
    let (code, v) = ask(&e).await;
    assert_eq!(code, 400);
    assert!(v["error"].as_str().unwrap().contains("nope"));
}

#[tokio::test]
async fn serves_flattened_specgraph_from_graph_dir_or_repo_root() {
    let fx = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sgui-core/tests/fixtures");
    for arg in [fx.join("specgraph-subdirs"), fx.join("repo-root")] {
        let (project, graph) = sgui_server::resolve_project(&arg);
        let g = graph.expect("specgraph found");
        let tmp = std::env::temp_dir();
        let paths = Paths {
            global: tmp.join("g/config.toml"),
            project: project.join(".sgui/config.toml"),
        };
        let url = spawn(sgui_server::router_with_graph(paths, tmp, Some(g))).await;
        let v: Value = reqwest::get(format!("{url}/api/graph"))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(v["nodes"].as_object().unwrap().len(), 3);
        assert_eq!(v["nodes"]["F-01"]["links"]["contains"][0], "B-01");
    }
    // `specgraph` dir: project config goes to its parent (the repo root)
    let (p, _) = sgui_server::resolve_project(&fx.join("repo-root/specgraph"));
    assert_eq!(p, fx.join("repo-root"));
    // no graph: 404 with a message
    let none = spawn(router(
        Paths {
            global: "g".into(),
            project: "p".into(),
        },
        std::env::temp_dir(),
    ))
    .await;
    let r = reqwest::get(format!("{none}/api/graph")).await.unwrap();
    assert_eq!(r.status(), 404);
}

// ---- `sgui check` and `serve --require-graph` on recorded broken/valid graphs ----
mod check_cli {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn golden(case: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../sgui-core/tests/golden/graphs")
            .join(case)
    }
    fn run(args: &[&str]) -> (i32, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_sgui")).args(args).output().unwrap();
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        );
        (o.status.code().unwrap(), text)
    }

    #[test]
    fn valid_graph_exits_zero_and_broken_graph_lists_codes() {
        let (code, out) = run(&["check", "--graph", golden("valid-all-types").to_str().unwrap()]);
        assert_eq!((code, out.contains("ok: 0 error")), (0, true), "{out}");
        let (code, out) = run(&["check", "--graph", golden("cycle-3").to_str().unwrap()]);
        assert_eq!(code, 1);
        assert!(out.contains("[depends_on_cycle]"), "{out}");
    }

    #[test]
    fn strict_turns_missing_pins_into_errors() {
        let g = golden("derived-no-pins");
        let g = g.to_str().unwrap();
        assert_eq!(run(&["check", "--graph", g]).0, 0);
        let (code, out) = run(&["check", "--graph", g, "--strict"]);
        assert_eq!(code, 1);
        assert!(out.contains("[pin_missing]"), "{out}");
    }

    #[test]
    fn schema_violations_are_reported_and_unreadable_input_exits_two() {
        let (code, out) = run(&["check", "--graph", golden("links-edge-not-array").to_str().unwrap()]);
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("[links_not_array]") && out.contains("[schema]"), "{out}");
        assert_eq!(run(&["check", "--graph", "/nonexistent/graph.json"]).0, 2);
    }

    #[test]
    fn serve_require_graph_refuses_an_invalid_graph() {
        let (code, out) = run(&["serve", golden("dup-id").to_str().unwrap(), "--require-graph"]);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("[duplicate_id]"), "{out}");
    }
}
