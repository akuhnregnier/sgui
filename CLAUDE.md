# sgui: Rust/WASM spec-graph UI

Interactive graph viewer for specgraph-format graphs (not hardcoded to it): Rust core, Leptos/WASM canvas viewer, native axum server. Plan: `~/wiki/sgui-plan.md`; format: `~/wiki/specgraph-format-notes.md`.

## The specgraph is the source of truth
`specgraph/` (sgui's own format) specifies behaviour, architecture (layers L-CORE/L-WEB/L-SERVER/L-E2E hold the module maps), UI, the test-id contract (`DOM-TESTIDS-*`), perf design, validation, the generator and the e2e setup. Read it before changing code; do not grep it blindly or load graph.json.
- `just spec ID` prints one node (JSON) plus the nodes linking to it (e.g. `just spec L-WEB`, `just spec DOM-TESTIDS-APP`, `just spec FND-JUSTFILE`).
- `just spec-search TERM` lists nodes whose JSON matches a regex (e.g. `just spec-search 'ctrl\+j'`).
- Feature nodes (all-caps, no number: MODES, NAV, PERF, ...) list their behaviours via `just spec FEATURE`.

## Commands (`just`; semantics in FND-JUSTFILE)
- `just setup` once; `just serve [PATH]` viewer + server on :8082; `just build` release; `just browse [PATH]` test-hooks viewer for browse-feedback.
- `just lint` (fmt, clippy -D warnings, tsc); `just fmt`; `just test` (= test-core + test-e2e + test-e2e-release); `just spec-check` (CI) = `check` + `spec-lint`; `just check [PATH]` strict specgraph validation (default `specgraph/`); `just gen` regenerates example graphs (git diff must stay empty).

## Hard rules
- Separation: runtime code (`crates/*/src`) holds no tests, examples, demos, sample data or test hooks, except co-located unit tests (`#[cfg(test)] mod tests`) and the opt-in cargo feature `test-hooks` (`window.__sgui`, only `just build-e2e`). Integration tests live in `crates/*/tests` and `e2e/`; data in `example-graphs/`, `web/example-graphs/`. (POL-SEP-01, DEC-COLOCTESTS)
- Fix root causes: no workarounds, silent fallbacks or skipped checks. (POL-NOWORK-01)
- CI (`.github/workflows/ci.yml`, POL-CI-01): one job per recipe (screenshot-fresh, lint, test-core, spec-check, test-e2e, test-e2e-release); setup in `.github/actions/setup` (trunk/wasm-bindgen pinned there, must match Cargo.lock). On CI Playwright retries 2x and perf thresholds scale by `SGUI_E2E_PERF_SLACK` (2). spec-check job = `just spec-check` (`check` + `spec-lint`: real `ursus` CLI from `just ursus-install`, built at the Cargo.lock ursus-core rev into `target/ursus-tools`; `ursus lint --strict` + `ursus check --strict` on specgraph and all example graphs) plus `just gen-check` (`just gen` must leave example-graphs/ and web/example-graphs/ unchanged, untracked files included).
- Done = `just lint && just test` both pass.
- Behaviour change = specgraph change in the same commit (enforced: `just spec-sync` and the CI job `spec-sync` fail a commit that touches `crates/*/src` without touching `specgraph/`; a change with no behaviour effect says `Spec: none (<reason>)` as a commit trailer; POL-SPEC-SYNC-01). Before pushing, review code and nodes together with the `ursus-coherence` skill. After changing ANY node, `just affected ID`, review each node it lists and act on it in the same commit; verification commands must not be weak (fail if the behavior breaks; no bare grep or filter that can match nothing): edit the existing node (or add one: right type, id, layer, links, no orphans, no near-duplicates), keep the test-id contract nodes complete, then `just check` must exit 0. CLAUDE.md stays short; detail goes into nodes.
- Spec-graph logic (model, loader, schemas, check, constraints, queries) and its golden data live in `ursus-core` (git dep pinned to an exact `rev` in `crates/sgui-core/Cargo.toml`, DEC-URSUS; never a path dep). Change it in the ursus repo, push, then bump the `rev` and `Cargo.lock`. sgui-core only re-exports it. The glossary text (`vocab` descriptions, usage, allowed pairs) and the Constraints panel (`query::constraints_of`) render ursus data; only sgui wording (edge verbs, shapes, colours) lives here, pinned by tests.
