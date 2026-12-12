# Golden fixtures (upstream specgraph behaviour)

Pure test DATA. Generated ONE-OFF on 2026-12-12 from upstream
[oco-adam/specgraph](https://github.com/oco-adam/specgraph) commit
`b93833dfca5e3b10c0c8359618309b49cf463fbe`, by running upstream code
(`graph_check.js`, the MCP `graph/loader.js` + `graph/query.js`, and the JSON
Schemas through ajv 2020-12) on the inputs here. It is NOT runnable at test
time and is never regenerated; no upstream code or schemas are vendored.
Tests only compare sgui's own implementation against these recorded outputs.

## graphs/<case>/

Tiny specgraph dirs (`graph.json` + `nodes/<ID>.json`, no `$schema`), one per
error class plus valid ones. `layer-*` (and `valid-layered`, `valid-all-types`)
are hand-made to exercise layer propagation (depends_on, contains, supersedes
pruning, multi-layer distances, diamonds). Several cases are intentionally
broken, so the dirs may not load; see `check.json` for what upstream reports.

## check.json

`{"<case>": {"path", "default": R, "strict": R}}` with
`R = {"errors":[E], "warnings":[E], "exit":int, "crashed"?:str}`;
`E = {"code","node","message", "target"?, "edge"?, "cycle"?, "category"?, "target_type"?}`.
Compare order-insensitively. `message` is the raw upstream text. Keys: every
`graphs/` case, `example:<dir>` (-> `<repo>/example-graphs/<dir>`),
`sgui-specgraph` (-> `<repo>/specgraph`), `fixture:specgraph-subdirs`
(-> `crates/sgui-core/tests/fixtures/specgraph-subdirs`); `path` is
repo-relative for those (`graphs/...` is relative to this dir). All example
graphs, sgui's specgraph and the subdirs fixture give zero errors/warnings in
both modes. The checker never crashed. `--strict` only changes `pin_missing`
(warning in default mode, error in strict).

| code | upstream message | node | target |
|---|---|---|---|
| duplicate_id | Duplicate node id in graph.json: X | X | |
| invalid_ref | Invalid node ref entry / id | null | |
| missing_path | Missing/invalid path for node ref X | X | |
| root_missing | graph.root references missing node: X | X | |
| missing_file | Missing node file for X | X | |
| parse_error | Failed to parse JSON for X | X | |
| not_object | Node file is not an object for X (null, number, string; arrays pass as objects) | X | |
| id_mismatch | graph.json id (X) does not match node.id | X (graph.json id) | |
| expected_type_mismatch | expectedType mismatch for X | X | |
| sha256_mismatch | sha256 mismatch for X | X | |
| links_not_object | links must be an object for X | X | |
| links_not_array | links.E must be an array for X | X (+edge) | |
| invalid_target | Invalid link target in X.links.E | X (+edge) | |
| self_link | Self-reference not allowed | X | X |
| missing_target | Missing link target: X.links.E -> Y | X | Y |
| layer_depends_feature | Invalid dependency inversion: layer X cannot depend_on feature Y | X | Y |
| foundation_depends_invalid | foundation X cannot depend_on <type> Y | X | Y (+target_type) |
| depends_on_cycle | depends_on cycle detected: A -> B -> A | first id (+cycle list) | |
| ambiguous_propagation | Ambiguous propagated decisions for N in category C | N (+category) | |
| pin_missing | X has derived_from Y but is missing a matching pins entry | X | Y |
| pin_mismatch | X pins Y at H but current source hash is H2 | X | Y |

## schema.json

`[{"kind":"graph|node|graph-index|manifest-lock","name","doc","valid", "keyword"?, "instancePath"?, "keywords"?, "note"?}]`.
`valid` is the ajv (2020-12, allErrors) verdict of the upstream schema for that
kind. For rejects `keyword`/`instancePath` are the first meaningful ajv error
(for node docs: from the matching branch schema, since the top level is a
oneOf), `keywords` all keywords seen. These are documentation only; compare
only `valid`.

`$schema` handling upstream: every schema accepts ANY string for `$schema`
(`{"type":"string"}`, no const); a non-string is rejected. Some quirks recorded
as cases: node `$schema` is allowed on every node type; `nodeSearchPaths` must
end in `.json`; `manifestedAt` is regex-only (impossible dates pass); graph
`root` has no id pattern; duplicate ids are not a schema error.

## query/<graph>.json

Upstream MCP query functions run on the graph loaded via `loadGraph`:
`{"graph", "nodeCount", "sampled":"all|every-7th", "step", "edgeCount", "edgeCounts":{type:n}, "edges"?:[[source,target,type]] (sorted, only if <=150 nodes), "nodes":{id:N}, "search":{query:[ids sorted]}}`,
`N = {"type","deps":[ids],"missing":[ids],"depsFull":[[id,depth]],"ancestors":[ids sorted],"constraining":[[id,origin,precedence_distance,via_layers]],"propagated":[[id,origin,precedence_distance,via_layers]],"layers":[[layerId,distance]],"ambiguity":int,"group"?:[ids]}`.
`group` only for feature/layer nodes. `constraining`, `deps` and `depsFull` are in
upstream order (compare as sets unless order matters to you). Graphs over 600
nodes are sampled with every 7th node in graph order (index 0, 7, 14, ...).
`search` keys include the empty string and whitespace-only queries (0 results;
upstream trims) and padded queries (trimmed, case-insensitive substring over
id/title/description/expectation/statement/verification/metadata).
