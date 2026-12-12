set shell := ["bash", "-cu"]

demo := "demos/sgui-variants"

# Copy example graph bundles + manifest (owned by the data agent) into the demo's static dir.
stage:
    mkdir -p {{demo}}/static/example-graphs
    rm -f {{demo}}/static/example-graphs/*.json
    cp web/example-graphs/*.json {{demo}}/static/example-graphs/

# Release builds of both apps (no test hooks).
build: stage
    cd crates/sgui-web && trunk build --release
    cd {{demo}} && trunk build --release

# Demo (variants) dev server, :8080
serve: stage
    cd {{demo}} && trunk serve --no-autoreload --address 127.0.0.1 --port 8080

# Runtime viewer dev server, :8082 (open with ?graph=<url> or the file picker)
serve-viewer:
    cd crates/sgui-web && trunk serve --no-autoreload --address 127.0.0.1 --port 8082

# Demo with `test-hooks` (window.__sgui), :8081; used by Playwright only.
serve-e2e: stage
    cd {{demo}} && trunk serve --no-autoreload --features test-hooks --address 127.0.0.1 --port 8081

test: test-core test-e2e

test-core:
    cargo test -p sgui-core

test-e2e: stage
    cd e2e && npx playwright test

lint:
    cargo fmt --all --check
    cargo clippy -p sgui-core --all-targets -- -D warnings
    cargo clippy -p sgui-web -p sgui-variants --target wasm32-unknown-unknown -- -D warnings
    cargo clippy -p sgui-variants --features test-hooks --target wasm32-unknown-unknown -- -D warnings
    cd e2e && npx tsc --noEmit

fmt:
    cargo fmt --all

setup:
    rustup target add wasm32-unknown-unknown
    cd e2e && npm install && npx playwright install chromium
