set shell := ["bash", "-cu"]

demo := "demos/sgui-variants"
upstream_ref := env_var_or_default("SPECGRAPH_REF", "/tmp/specgraph-ref-sgui")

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

# Runtime viewer on :8082. `just serve-viewer project=PATH`: PATH = a specgraph dir (holds graph.json) or a repo
# root holding specgraph/; it is auto-loaded (flattened by the server at /api/graph) and project settings go to
# .sgui/config.toml under the repo root. Fails if PATH is not a specgraph. No project: file picker only.
serve-viewer project="": build-viewer
    cargo run -q -p sgui-server -- serve {{ if project == "" { "." } else { project } }} --assets crates/sgui-web/dist {{ if project == "" { "" } else { "--require-graph" } }}

# Demo (10 variants) behind `sgui serve` on :8080: settings, persisted theme and LLM proxy work.
serve project=".": stage
    cd {{demo}} && trunk build
    cargo run -q -p sgui-server -- serve {{project}} --assets {{demo}}/dist --addr 127.0.0.1:8080

# Demo with `test-hooks` (window.__sgui); used by Playwright only (it picks a random port per run).
serve-e2e port="8081": stage
    cd {{demo}} && trunk serve --no-autoreload --features test-hooks --address 127.0.0.1 --port {{port}}

test: test-core test-e2e

# Clone + build the upstream specgraph reference if absent (parity tests need it; see tools/README.md).
upstream:
    if [ ! -d "{{upstream_ref}}/.git" ]; then git clone https://github.com/oco-adam/specgraph "{{upstream_ref}}"; fi
    if [ ! -d "{{upstream_ref}}/node_modules" ]; then cd "{{upstream_ref}}" && npm install; fi
    if [ ! -f "{{upstream_ref}}/packages/mcp/dist/graph/query.js" ]; then cd "{{upstream_ref}}/packages/mcp" && npx tsc -p tsconfig.json; fi

# SGUI_REQUIRE_UPSTREAM makes the upstream parity tests fail instead of skipping when node/upstream is missing.
test-core: upstream
    SGUI_REQUIRE_UPSTREAM=1 cargo test -p sgui-core -p sgui-server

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

setup: upstream
    rustup target add wasm32-unknown-unknown
    cd e2e && npm install && npx playwright install chromium
