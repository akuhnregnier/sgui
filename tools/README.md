# tools

`node tools/build.js` regenerates everything and validates it (exit 1 on any failure).

- Writes `example-graphs/NN-name/` (graph.json + nodes/<kind>/<ID>.json) and `web/example-graphs/NN-name.json` bundles `{graph, nodes}`.
- Writes `web/example-graphs/manifest.json`: `{id,file,title,description,nodeCount,edgeCount,nodeTypes{type:count}}` per graph.
- Validates with ajv 2020 against upstream schemas, then runs upstream `graph_check.js`.
- Needs a clone of oco-adam/specgraph with `npm install` at `$SPECGRAPH_REF` (default `/tmp/specgraph-ref-sgui`).
- `small.js` (01-04 hand-written), `gen.js` + `vocab.js` (05-10, seeded, deterministic), `lib.js` helpers.
