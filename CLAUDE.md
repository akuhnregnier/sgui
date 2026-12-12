# sgui: Rust/WASM spec-graph UI

Interactive graph viewer for specgraph-format graphs (not hardcoded to it). Plan: `~/wiki/sgui-plan.md`; format: `~/wiki/specgraph-format-notes.md`.

## Commands (`just`)
- `just setup` one-off: wasm target, e2e npm deps, Playwright chromium (also needs `trunk`, `wasm-bindgen`, `just` via brew).
- `just serve` dev server on http://127.0.0.1:8080 ; `just build` release into `crates/sgui-web/dist`.
- `just test` = `test-core` (cargo test, incl. proptest) + `test-e2e` (Playwright; starts `just serve` itself).
- `just lint` = fmt check, clippy `-D warnings` (core native, web wasm32), `tsc` on e2e. `just fmt` fixes formatting.
- `just stage` copies `web/graphs/*.json` + `graphs/manifest.json` into `crates/sgui-web/static/graphs` (gitignored). `graphs/`, `web/graphs/` belong to the data agent.

## Architecture
- `crates/sgui-core` (pure, native-testable): `model` (Graph/Node/Edge), `mapping` (Mapping config + `specgraph`/`generic` presets, `load`; bundle `{graph, nodes:{ID:node}}` or `{nodes:[], edges:[]}`), `layout` (fjadra force: link/charge/center/collide, hard overlap separation, `drag_*` with neighbour springs, `Params`), `paths` (petgraph: simple paths, shortest, edge-type filter), `filter` (serde DSL `{"op": all|type|text|edge_type|neighbourhood|path|and|or|not}` -> visibility mask).
- `crates/sgui-web` (Leptos CSR + trunk): `ctx.rs` (signals + non-reactive `Sim` for the hot path), `render.rs` (canvas2D draw loop, pan/zoom/select/drag/hover, `window.__sgui`), `panels.rs` (params, filter, LLM, path, selection), `app.rs` (chrome: header, arrows, graph select, theme, persistence, manifest), `api.rs` (ALL persistence + LLM transport: `load_settings`, `save_settings`, `llm_complete`; swap to `/api/*` later), `variants/`.
- Manifest: `/graphs/manifest.json` (array or `{graphs:[..]}`; entries string or `{id,name,file}`; files resolved under `/graphs/<basename>`). If absent/invalid the app falls back to two embedded fixtures in `crates/sgui-web/fixtures/`.
- Settings live in localStorage key `sgui.settings` (llm, theme auto|light|dark, variant, graph, params). Variant also in URL hash (`#v03`; hash wins).
- Hidden (filtered) nodes still take part in the layout; they are just not drawn or hit-tested.

## test-id contract (stable; all variants must keep it)
Chrome (owned by `app.rs`, always present): `app` (data-variant, data-graph), `variant-prev`, `variant-next`, `variant-name` (data-variant), `graph-select`, `theme-toggle` (flips light/dark override), `theme-auto`, `node-count` (data-ready, data-total, data-visible). `<html data-theme=light|dark data-theme-pref=auto|light|dark>`.
Body (provided by `shell::default_shell`; a custom variant must provide equivalents): `canvas`, `selected-node` (text = id), `selected-json`, `filter-input`, `filter-apply`, `filter-clear`, `filter-error`, `llm-input`, `llm-run`, `llm-error`, `llm-endpoint`, `llm-key`, `llm-model`, `path-from`, `path-to`, `path-edge-type`, `path-max-len`, `path-shortest`, `path-apply`, `path-count`, `params`, `params-reset`, `param-<field>` per `Params` field.
Debug hook: `window.__sgui.snapshot()` -> `{ready, nodes:[{id,type,x,y,r,sx,sy,visible}], edges:[[from,to,type]], overlaps, settled, selected, visibleCount, k}` (`sx/sy` are page coordinates, usable with `page.mouse`); `window.__sgui.settle()`.

## E2E (`e2e/`)
One suite `tests/variants.spec.ts` loops over `v01..v10`; helpers/fixtures in `fixtures.ts` (`app` page object; `mockLlm` intercepts the OpenAI-compatible endpoint at the `api.rs` boundary). Add behaviours as a new test inside the loop, not per-variant specs. Tests pick data from the live snapshot, so they work with any graph in the manifest.

## How to write a variant
1. Edit only `crates/sgui-web/src/variants/vNN.rs`; it exports `pub fn variant() -> Variant { id, name, view }` (contract in `variants/mod.rs`; id must be `vNN`).
2. Simplest: `view: || default_shell(Style { curved: true, node_scale: 1.3, ..Style::default() })`. `Style` (ctx.rs) tweaks the shared renderer (labels, curved edges, arrows, node scale, grid).
3. Custom layout: compose `panels::*` and `render::GraphCanvas` in your own view, keeping the test ids above. Read state with `expect_context::<Ctx>()`; do not touch `app.rs` chrome.
4. Run `just lint && just test`.
