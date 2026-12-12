use clap::{Parser, Subcommand};
use sgui_server::{config::Paths, resolve_project, router_with_graph};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "sgui")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Serve the app, `/api/config` and `/api/llm` for a project directory.
    Serve {
        /// Project: a repo root containing `specgraph/graph.json`, or the dir containing `graph.json`.
        /// Served at `/api/graph`; project settings live in `.sgui/config.toml` under the repo root
        /// (the graph dir's parent when it is named `specgraph`).
        #[arg(default_value = ".")]
        project_dir: PathBuf,
        /// Exit with an error unless `project_dir` holds a specgraph.
        #[arg(long)]
        require_graph: bool,
        /// Built wasm app to serve (trunk `dist`).
        #[arg(long, default_value = "crates/sgui-web/dist")]
        assets: PathBuf,
        #[arg(long, default_value = "127.0.0.1:8082")]
        addr: String,
    },
    /// Validate a specgraph: JSON Schemas for every document plus the graph integrity checks.
    Check {
        /// `graph.json`, its directory, or a repo root holding `specgraph/`.
        #[arg(long, default_value = ".")]
        graph: PathBuf,
        /// Missing `derived_from` pins are errors, not warnings.
        #[arg(long)]
        strict: bool,
    },
}

#[tokio::main]
async fn main() {
    let (project_dir, require_graph, assets, addr) = match Cli::parse().cmd {
        Cmd::Check { graph, strict } => std::process::exit(run_check(&graph, strict)),
        Cmd::Serve {
            project_dir,
            require_graph,
            assets,
            addr,
        } => (project_dir, require_graph, assets, addr),
    };
    if require_graph {
        if let Err(e) = sgui_core::specdir::find_graph_dir(&project_dir) {
            eprintln!("error: {e}");
            std::process::exit(2);
        }
        if run_check(&project_dir, false) != 0 {
            std::process::exit(2);
        }
    }
    let (project, graph) = resolve_project(&project_dir);
    let paths = Paths::discover(&project);
    match &graph {
        Some(g) => println!("specgraph:      {}", g.display()),
        None => println!("specgraph:      none (file picker only)"),
    }
    println!(
        "global config:  {}\nproject config: {}",
        paths.global.display(),
        paths.project.display()
    );
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind");
    println!("sgui listening on http://{}", listener.local_addr().expect("addr"));
    axum::serve(listener, router_with_graph(paths, assets, graph))
        .await
        .expect("serve");
}

/// Print the findings of `sgui_core::validate::validate_dir`; exit code 0 = valid, 1 = errors, 2 = unreadable.
fn run_check(graph: &std::path::Path, strict: bool) -> i32 {
    match sgui_core::validate::validate_dir(graph, strict) {
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
        Ok(r) => {
            for (tag, list) in [("ERROR", &r.errors), ("WARN ", &r.warnings)] {
                for i in list {
                    eprintln!("{tag} [{}] {}", i.code, i.message);
                }
            }
            println!(
                "{}: {} error(s), {} warning(s)",
                if r.is_ok() { "ok" } else { "FAIL" },
                r.errors.len(),
                r.warnings.len()
            );
            i32::from(!r.is_ok())
        }
    }
}
