# tools

`node tools/build.js` regenerates everything and validates it (exit 1 on any failure).

- Writes `example-graphs/NN-name/` (graph.json + nodes/<kind>/<ID>.json) and `web/example-graphs/NN-name.json` bundles `{graph, nodes}`.
- Writes `web/example-graphs/manifest.json`: `{id,file,title,description,hasConstraints,nodeCount,edgeCount,nodeTypes{type:count}}` per graph; `hasConstraints` is true iff any node has `constraints[]` or a `constrains` edge.
- Validates with ajv 2020 against upstream schemas, then runs upstream `graph_check.js`.
- Needs a clone of oco-adam/specgraph with `npm install` at `$SPECGRAPH_REF` (default `/tmp/specgraph-ref-sgui`).
- `small.js` (01-04 hand-written), `gen.js` + `vocab.js` (05-10, seeded, deterministic), `lib.js` helpers.
- Constraint mix: graphs 01, 02, 05, 09 are stripped of all `constraints[]` and `constrains` edges in `build.js` (`NO_CONSTRAINTS`; former constrainers stay attached via `contains`/`depends_on`). 03 and 04 have multi-level `contains` nesting with policies on whole features (propagation demos).
