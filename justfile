set shell := ["bash", "-cu"]

demo := "demos/sgui-variants"

# Copy example graph bundles + manifest (owned by the data agent) into the demo's static dir.
stage:
    mkdir -p {{demo}}/static/example-graphs
    rm -f {{demo}}/static/example-graphs/*.json
    cp web/example-graphs/*.json {{demo}}/static/example-graphs/

# Release builds of everything (no test hooks).
build: stage
    cargo build --release -p sgui-server
    cd crates/sgui-web && trunk build --release
    cd {{demo}} && trunk build --release

build-viewer:
    cd crates/sgui-web && trunk build

build-server:
    cargo build -p sgui-server

# Demo (variants) dev server, :8080
serve: stage
    cd {{demo}} && trunk serve --no-autoreload --address 127.0.0.1 --port 8080

# Runtime: viewer + /api/config + /api/llm on :8082 for a project dir (default: this dir).
serve-viewer project=".": build-viewer
    cargo run -q -p sgui-server -- serve {{project}} --assets crates/sgui-web/dist

# Demo with the real backend (settings + LLM work), :8083. Plain `just serve` has no backend.
serve-demo-full project=".": stage
    cd {{demo}} && trunk build
    cargo run -q -p sgui-server -- serve {{project}} --assets {{demo}}/dist --addr 127.0.0.1:8083

# Demo with `test-hooks` (window.__sgui), :8081; used by Playwright only.
serve-e2e: stage
    cd {{demo}} && trunk serve --no-autoreload --features test-hooks --address 127.0.0.1 --port 8081

test: test-core test-e2e

test-core:
    cargo test -p sgui-core -p sgui-server

test-e2e: stage build-viewer build-server
    cd e2e && npx playwright test

lint:
    cargo fmt --all --check
    cargo clippy -p sgui-core -p sgui-server --all-targets -- -D warnings
    cargo clippy -p sgui-web -p sgui-variants --target wasm32-unknown-unknown -- -D warnings
    cargo clippy -p sgui-variants --features test-hooks --target wasm32-unknown-unknown -- -D warnings
    cd e2e && npx tsc --noEmit

fmt:
    cargo fmt --all

setup:
    rustup target add wasm32-unknown-unknown
    cd e2e && npm install && npx playwright install chromium
