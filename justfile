set shell := ["bash", "-cu"]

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

# Serve the test-hooks viewer (window.__sgui) through the real server, for the browse-feedback skill (`.browse-feedback.json`); never for users.
browse project="example-graphs/03-layered-webapp": build-e2e build-server
    p="{{project}}"; p="${p#project=}"; exec target/debug/sgui serve "$p" --assets target/e2e-dist --addr 127.0.0.1:0 --require-graph

test: test-core test-e2e

test-core:
    cargo test -p sgui-core -p sgui-server
    cargo test -p sgui-web --lib

# Validate a specgraph (JSON Schemas + integrity checks): `just check` (this repo's specgraph/), `just check example-graphs/03-layered-webapp`.
check path="specgraph":
    cargo run -q -p sgui-server -- check --graph {{path}} --strict

# Regenerate example-graphs/ and web/example-graphs/ (deterministic; validated by sgui-core); `git diff` shows any change.
gen:
    cargo run -q -p sgui-gen

test-e2e: build-e2e build-server test-e2e-release
    cd e2e && npx playwright test

# Lean e2e of the RELEASE viewer (no test hooks) served by the real `sgui serve`: real key events, as users run `just serve`.
test-e2e-release: build-server
    cd crates/sgui-web && trunk build --release --dist ../../target/rel-dist
    cd e2e && npx playwright test -c playwright.release.config.ts

# Regenerate docs/screenshot.png + docs/screenshot.stamp (inputs: docs/screenshot.inputs). Run after any UI change and commit both.
screenshot: build-e2e build-server
    cd e2e && node screenshot.ts

# Fails if the committed screenshot stamp does not match the current inputs (POSIX tools only; used by CI).
check-screenshot:
    @[ "$(scripts/screenshot-hash.sh)" = "$(cat docs/screenshot.stamp)" ] || { echo 'screenshot is stale: run `just screenshot` and commit docs/screenshot.png and docs/screenshot.stamp' >&2; exit 1; }

lint: check-screenshot
    cargo fmt --all --check
    cargo clippy -p sgui-core -p sgui-server -p sgui-gen --all-targets -- -D warnings
    cargo clippy -p sgui-web --target wasm32-unknown-unknown -- -D warnings
    cargo clippy -p sgui-web --features test-hooks --target wasm32-unknown-unknown -- -D warnings
    cd e2e && npx tsc --noEmit

fmt:
    cargo fmt --all

setup:
    rustup target add wasm32-unknown-unknown
    cd e2e && npm install && npx playwright install chromium

# Print specgraph node ID (JSON) and the nodes that link to it: `just spec NAV-03`.
spec id:
    @f=$(jq -r --arg i "{{id}}" '.nodes[]|select(.id==$i)|.path' specgraph/graph.json); [ -n "$f" ] || { echo "no node {{id}}" >&2; exit 1; }; jq 'del(."$schema")' "specgraph/$f"; echo "--- linked from:"; jq -r --arg i "{{id}}" 'select(any(.links[]?[]?; .==$i))|"\(.id)\t\(.links|to_entries|map(select(.value|index($i))|.key)|join(","))"' specgraph/nodes/*/*.json

# List specgraph nodes whose JSON matches TERM (case-insensitive regex): `just spec-search testid`.
spec-search term:
    @jq -r --arg t "{{term}}" 'select(tostring|test($t;"i"))|"\(.id)\t\(.title)"' specgraph/nodes/*/*.json
