use clap::{Parser, Subcommand};
use sgui_server::{config::Paths, router};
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
        /// Project directory (holds `.sgui/config.toml`).
        #[arg(default_value = ".")]
        project_dir: PathBuf,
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
        assets,
        addr,
    } = Cli::parse().cmd;
    let paths = Paths::discover(&project_dir);
    println!(
        "global config:  {}\nproject config: {}",
        paths.global.display(),
        paths.project.display()
    );
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind");
    println!("sgui listening on http://{}", listener.local_addr().expect("addr"));
    axum::serve(listener, router(paths, assets)).await.expect("serve");
}
