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

test: test-core test-e2e test-e2e-release

test-core:
    cargo test -p sgui-core -p sgui-server
    cargo test -p sgui-web --lib

# Validate a specgraph (JSON Schemas + integrity checks): `just check` (this repo's specgraph/), `just check example-graphs/03-layered-webapp`.
check path="specgraph":
    cargo run -q -p sgui-server -- check --graph {{path}} --strict

# Regenerate example-graphs/ and web/example-graphs/ (deterministic; validated by sgui-core); `git diff` shows any change.
gen:
    cargo run -q -p sgui-gen

test-e2e: build-e2e build-server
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

# Install the real `ursus` CLI (package ursus-cli) into target/ursus-tools at the rev pinned for ursus-core in Cargo.lock (single source of truth); skipped when that rev is already installed.
ursus-install:
    #!/usr/bin/env bash
    set -euo pipefail
    rev=$(sed -n 's|^source = "git+https://github.com/akuhnregnier/ursus?rev=\([0-9a-f]*\)#.*|\1|p' Cargo.lock | head -n1)
    [ -n "$rev" ] || { echo "no ursus-core rev in Cargo.lock" >&2; exit 1; }
    root=target/ursus-tools
    if [ "$(cat "$root/.rev" 2>/dev/null)" = "$rev" ] && [ -x "$root/bin/ursus" ]; then echo "ursus $rev already installed"; exit 0; fi
    cargo install --git https://github.com/akuhnregnier/ursus --rev "$rev" --locked --root "$root" --force ursus-cli
    echo "$rev" > "$root/.rev"

# Real ursus CLI on this repo's specgraph and all example graphs. Fails on any finding: `ursus lint --strict` exits 1 on findings (without --strict it always exits 0), and
# any `ursus check --strict` failure. The lint components report is informational (printed, never fails by itself).
spec-lint: ursus-install
    #!/usr/bin/env bash
    set -euo pipefail
    u=target/ursus-tools/bin/ursus
    $u lint --strict -g specgraph
    $u check --strict -g specgraph
    for d in example-graphs/*/; do $u check --strict -g "${d%/}"; done

# Runtime code whose change must travel with a specgraph change (POL-SPEC-SYNC-01); the paths are sgui's, the rule is ursus'.
sync_code := "--code crates/sgui-core/src --code crates/sgui-web/src --code crates/sgui-server/src"

# Every commit in RANGE (default: the last one) that touches runtime code must also touch specgraph/ or carry `Spec: none (<reason>)` / `Spec: ID...`.
spec-sync range="HEAD^..HEAD": ursus-install
    target/ursus-tools/bin/ursus sync {{range}} {{sync_code}} -g specgraph

# Same rule for the staged change and a commit message file, e.g. as a commit-msg hook: `just spec-sync-staged "$1"`.
spec-sync-staged msgfile: ursus-install
    target/ursus-tools/bin/ursus sync --staged {{msgfile}} {{sync_code}} -g specgraph

# Nodes to revisit after changing node ID: what it constrains, decides and what depends on it (`ursus affected`).
affected id: ursus-install
    @target/ursus-tools/bin/ursus affected {{id}} -g specgraph

# CI spec job: sgui's own strict check plus the real ursus CLI checks.
spec-check: check spec-lint gen-check

# Fails if `just gen` changes or adds anything under example-graphs/ or web/example-graphs/ (stale or non-deterministic generator).
gen-check: gen
    @[ -z "$(git status --porcelain -- example-graphs web/example-graphs)" ] || { git status --short -- example-graphs web/example-graphs >&2; echo 'generator output is stale or non-deterministic: run `just gen` and commit' >&2; exit 1; }
