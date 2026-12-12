# tools

`node tools/build.js` regenerates everything and validates it (exit 1 on any failure).

- Writes `example-graphs/NN-name/` (graph.json + nodes/<kind>/<ID>.json) and `web/example-graphs/NN-name.json` bundles `{graph, nodes}`.
- Writes `web/example-graphs/manifest.json`: `{id,file,title,description,hasConstraints,nodeCount,edgeCount,nodeTypes{type:count}}` per graph; `hasConstraints` is true iff any node has `constraints[]` or a `constrains` edge.
- Validates with ajv 2020 against upstream schemas, then runs upstream `graph_check.js`.
- Needs a clone of oco-adam/specgraph with `npm install` at `$SPECGRAPH_REF` (default `/tmp/specgraph-ref-sgui`).
- `small.js` (01-04 hand-written), `gen.js` + `vocab.js` (05-10, seeded, deterministic), `lib.js` helpers.
- Constraint mix: graphs 01, 02, 05, 09 are stripped of all `constraints[]` and `constrains` edges in `build.js` (`NO_CONSTRAINTS`; former constrainers stay attached via `contains`/`depends_on`). 03 and 04 have multi-level `contains` nesting with policies on whole features (propagation demos).
- Manifest also carries `notes` (which constraint cases to select per graph; additive, optional). 07 keeps only `constraints[]` strings (`STRINGS_ONLY` in `build.js`); 03/04 hand-built cases: direct, multi-level `contains`, multiple constrainers, multi-parent union, layer propagation (+ supersedes pruning in 04).
- Upstream cross-check: `node tools/crosscheck.js` compiles upstream `packages/mcp` with tsc into `$SPECGRAPH_MCP_DIST` (default `/tmp/specgraph-mcp-dist`), runs `getEffectiveConstraints` on every node of every bundle (every 7th node for >600-node graphs) and writes `tools/upstream-expected/*.json` (constrainer id, origin, precedence_distance, via_layers). `cargo test -p sgui-core --test upstream_constraints` replays the same graphs through `sgui-core` and asserts identical sets, origins, distances and layer order. Re-run `crosscheck.js` after every `build.js`.
