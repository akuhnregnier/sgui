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
}

#[tokio::main]
async fn main() {
    let Cmd::Serve {
        project_dir,
        require_graph,
        assets,
        addr,
    } = Cli::parse().cmd;
    if require_graph {
        if let Err(e) = sgui_core::specdir::find_graph_dir(&project_dir) {
            eprintln!("error: {e}");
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
