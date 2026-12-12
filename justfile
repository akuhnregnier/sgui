set shell := ["bash", "-cu"]

# Copy example graphs (owned by the data agent) into the trunk static dir; falls back to embedded fixtures if absent.
stage:
    mkdir -p crates/sgui-web/static/graphs
    rm -f crates/sgui-web/static/graphs/*.json
    -cp web/graphs/*.json crates/sgui-web/static/graphs/ 2>/dev/null
    -cp graphs/manifest.json crates/sgui-web/static/graphs/ 2>/dev/null

build: stage
    cd crates/sgui-web && trunk build --release

serve: stage
    cd crates/sgui-web && trunk serve --no-autoreload --address 127.0.0.1 --port 8080

test: test-core test-e2e

test-core:
    cargo test -p sgui-core

test-e2e: stage
    cd e2e && npx playwright test

lint:
    cargo fmt --all --check
    cargo clippy -p sgui-core --all-targets -- -D warnings
    cargo clippy -p sgui-web --target wasm32-unknown-unknown -- -D warnings
    cd e2e && npx tsc --noEmit

fmt:
    cargo fmt --all

setup:
    rustup target add wasm32-unknown-unknown
    cd e2e && npm install && npx playwright install chromium
