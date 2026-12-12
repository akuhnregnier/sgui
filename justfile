set shell := ["bash", "-cu"]

upstream_ref := env_var_or_default("SPECGRAPH_REF", "/tmp/specgraph-ref-sgui")

# Release builds (no test hooks): server binary + viewer.
build:
    cargo build --release -p sgui-server
    cd crates/sgui-web && trunk build --release

build-viewer:
    cd crates/sgui-web && trunk build

# Viewer with the `window.__sgui` test hooks, for Playwright only (never serve this to users).
build-e2e:
    cd crates/sgui-web && trunk build --features test-hooks --dist ../../target/e2e-dist

build-server:
    cargo build -p sgui-server

# Run the viewer on :8082. `just serve PATH` (or `just serve project=PATH`): PATH = a specgraph dir (holds graph.json) or a repo root
# holding specgraph/; it is auto-loaded (flattened by the server at /api/graph) and project settings go to
# .sgui/config.toml under the repo root. Fails if PATH is not a specgraph. No project: file picker only.
# Try the bundled examples with e.g. `just serve example-graphs/03-layered-webapp`.
serve project="": build-viewer
    p="{{project}}"; p="${p#project=}"; if [ -z "$p" ]; then cargo run -q -p sgui-server -- serve . --assets crates/sgui-web/dist; else cargo run -q -p sgui-server -- serve "$p" --assets crates/sgui-web/dist --require-graph; fi

test: test-core test-e2e

# Clone + build the upstream specgraph reference if absent (parity tests need it; see tools/README.md).
upstream:
    if [ ! -d "{{upstream_ref}}/.git" ]; then git clone https://github.com/oco-adam/specgraph "{{upstream_ref}}"; fi
    if [ ! -d "{{upstream_ref}}/node_modules" ]; then cd "{{upstream_ref}}" && npm install; fi
    if [ ! -f "{{upstream_ref}}/packages/mcp/dist/graph/query.js" ]; then cd "{{upstream_ref}}/packages/mcp" && npx tsc -p tsconfig.json; fi

# SGUI_REQUIRE_UPSTREAM makes the upstream parity tests fail instead of skipping when node/upstream is missing.
test-core: upstream
    SGUI_REQUIRE_UPSTREAM=1 cargo test -p sgui-core -p sgui-server

test-e2e: build-e2e build-server
    cd e2e && npx playwright test

lint:
    cargo fmt --all --check
    cargo clippy -p sgui-core -p sgui-server --all-targets -- -D warnings
    cargo clippy -p sgui-web --target wasm32-unknown-unknown -- -D warnings
    cargo clippy -p sgui-web --features test-hooks --target wasm32-unknown-unknown -- -D warnings
    cd e2e && npx tsc --noEmit

fmt:
    cargo fmt --all

setup: upstream
    rustup target add wasm32-unknown-unknown
    cd e2e && npm install && npx playwright install chromium
