# sgui: Rust/WASM spec-graph UI

Interactive graph viewer for specgraph-format graphs (not hardcoded to it). Plan: `~/wiki/sgui-plan.md`; format: `~/wiki/specgraph-format-notes.md`.

## Separation rule (keep it)
Runtime code (`crates/*`) contains NO tests, examples, demos, sample data or test hooks beyond the opt-in cargo feature `test-hooks`.
- Runtime: `crates/sgui-core` (pure logic), `crates/sgui-web` (library + plain viewer bin; builds/runs with zero variant or demo code).
- Demo: `demos/sgui-variants` (10 variants, arrows, example-graph picker) depends on the runtime library, never the reverse.
- Tests: `crates/sgui-core/tests` (Rust), `e2e/` (Playwright, drives the demo built with `--features test-hooks`).
- Data: `example-graphs/`, `web/example-graphs/` (owned by the data agent; staged into the demo by `just stage`).
- `window.__sgui` exists only with `--features test-hooks` (off by default, only `just serve-e2e` enables it).

## Commands (`just`)
- `just setup` one-off: wasm target, e2e npm deps, Playwright chromium (also needs `trunk`, `wasm-bindgen`, `just` via brew).
- `just serve` demo on http://127.0.0.1:8080; `just serve-viewer` runtime viewer on :8082 (`?graph=<url>` or file picker); `just build` release builds of both.
- `just test` = `test-core` (cargo test incl. proptest) + `test-e2e` (Playwright; starts `just serve-e2e` on :8081 itself).
- `just lint` = fmt check, clippy `-D warnings` (core native; web+demo wasm32, also with `test-hooks`), `tsc` on e2e. `just fmt` fixes formatting.

## Architecture
- `crates/sgui-core`: `model` (Graph/Node/Edge), `mapping` (Mapping config + `specgraph`/`generic` presets, `load`; bundle `{graph, nodes:{ID:node}}` or `{nodes:[], edges:[]}`), `layout` (fjadra force: link/charge/center/collide, hard overlap separation, `drag_*` with neighbour springs, `Params`), `paths` (petgraph: simple paths, shortest, edge-type filter), `filter` (serde DSL `{"op": all|type|text|edge_type|neighbourhood|path|and|or|not}` -> visibility mask).
- `crates/sgui-web` (Leptos CSR): `ctx.rs` (signals + non-reactive `Sim` for the hot path), `render.rs` (canvas2D loop, pan/zoom/select/drag/hover, feature-gated `__sgui` hook), `panels.rs` (params, filter, LLM, path, selection), `shell.rs` (`default_shell`), `chrome.rs` (`init()` wiring: context, theme, persistence; `StatusControls`), `variant.rs` (`Variant` contract), `api.rs` (ALL persistence + LLM transport: `load_settings`, `save_settings`, `llm_complete`; swap to `/api/*` later), `main.rs` (runtime viewer).
- `demos/sgui-variants`: `app.rs` (arrows, URL hash, graph picker, manifest), `variants/` (registry + `v01..v10`).
- Manifest: `/example-graphs/manifest.json` (array or `{graphs:[..]}`; entries `{id,title|name,file}`; files resolved under `/example-graphs/<basename>`); demo shows an error if missing (`just stage`).
- Settings: localStorage `sgui.settings` (llm, theme auto|light|dark, params). Demo-only state: `sgui-demo` (variant, graph); variant also in URL hash (`#v03`, hash wins).
- Hidden (filtered) nodes still take part in the layout; they are just not drawn or hit-tested.

## test-id contract (stable; all variants must keep it)
Demo chrome (always present): `app` (data-variant, data-graph), `variant-prev`, `variant-next`, `variant-name` (data-variant), `graph-select`. Shared (`chrome::StatusControls`): `theme-toggle` (flips light/dark override), `theme-auto`, `node-count` (data-ready, data-total, data-visible). `<html data-theme=light|dark data-theme-pref=auto|light|dark>`.
Body (`shell::default_shell`; a custom variant must provide equivalents): `canvas`, `selected-node` (text = id), `selected-json`, `filter-input`, `filter-apply`, `filter-clear`, `filter-error`, `llm-input`, `llm-run`, `llm-error`, `llm-endpoint`, `llm-key`, `llm-model`, `path-from`, `path-to`, `path-edge-type`, `path-max-len`, `path-shortest`, `path-apply`, `path-count`, `params`, `params-reset`, `param-<field>` per `Params` field. Viewer only: `graph-file`.
Test hook (`test-hooks` feature): `window.__sgui.snapshot()` -> `{ready, nodes:[{id,type,x,y,r,sx,sy,visible}], edges:[[from,to,type]], overlaps, settled, selected, visibleCount, k}` (`sx/sy` are page coordinates for `page.mouse`); `window.__sgui.settle()`.

## E2E (`e2e/`)
One suite `tests/variants.spec.ts` loops over `v01..v10`; helpers in `fixtures.ts` (`app` page object, uncaught page errors fail tests; `mockLlm` intercepts the OpenAI-compatible endpoint at the `api.rs` boundary). Add behaviours as a new test inside the loop, not per-variant specs. Tests read data from the live snapshot, so they work with any graphs in the manifest (need >= 2).

## How to write a variant
1. Edit only `demos/sgui-variants/src/variants/vNN.rs`; it exports `pub fn variant() -> Variant { id, name, view }` (id must be `vNN`).
2. Simplest: `view: || default_shell(Style { curved: true, node_scale: 1.3, ..Style::default() })`. `Style` (sgui_web::ctx) tweaks the shared renderer (labels, curved edges, arrows, node scale, grid).
3. Custom layout: compose `sgui_web::panels::*` and `render::GraphCanvas` in your own view, keeping the test ids above. Read state with `expect_context::<Ctx>()`; do not touch `app.rs` chrome.
4. Run `just lint && just test`.
