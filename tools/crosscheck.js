#!/usr/bin/env node
// Runs UPSTREAM `getEffectiveConstraints` (packages/mcp/src/graph/query.ts, compiled with tsc) on every
// example graph bundle and writes tools/upstream-expected/<graph>.json:
//   { "<nodeId>": [[constrainerId, origin, precedence_distance, [via_layers...]], ...] }   (non-empty nodes only)
// `crates/sgui-core/tests/upstream_constraints.rs` replays the same graphs through sgui-core and compares.
// Large graphs are sampled (every STEP-th node) to keep the snapshot small. Usage: node tools/crosscheck.js
const fs = require('fs'), path = require('path'), { spawnSync } = require('child_process'), { pathToFileURL } = require('url');
const REF = process.env.SPECGRAPH_REF || '/tmp/specgraph-ref-sgui';
const DIST = process.env.SPECGRAPH_MCP_DIST || '/tmp/specgraph-mcp-dist';
const ROOT = path.join(__dirname, '..'), OUT = path.join(__dirname, 'upstream-expected');
const MAX_NODES = 600, STEP = 7;
(async () => {
  if (!fs.existsSync(DIST + '/graph/query.js')) {
    const r = spawnSync(`${REF}/node_modules/.bin/tsc`, ['-p', `${REF}/packages/mcp/tsconfig.json`, '--outDir', DIST], { stdio: 'inherit' });
    if (r.status) process.exit(1);
    fs.writeFileSync(DIST + '/package.json', '{"type":"module"}');
  }
  const { getEffectiveConstraints } = await import(pathToFileURL(DIST + '/graph/query.js'));
  fs.rmSync(OUT, { recursive: true, force: true }); fs.mkdirSync(OUT, { recursive: true });
  for (const f of fs.readdirSync(path.join(ROOT, 'web/example-graphs')).filter((f) => f !== 'manifest.json')) {
    const b = JSON.parse(fs.readFileSync(path.join(ROOT, 'web/example-graphs', f)));
    const ids = b.graph.nodes.map((n) => n.id), nodesById = new Map(ids.map((i) => [i, b.nodes[i]]));
    const graph = { nodesById };
    const step = ids.length > MAX_NODES ? STEP : 1, out = {};
    ids.forEach((id, i) => {
      if (i % step) return;
      const r = getEffectiveConstraints(graph, id);
      if (r.constraining_nodes.length) out[id] = r.constraining_nodes.map((c) => [c.id, c.origin, c.precedence_distance, c.via_layers]);
    });
    fs.writeFileSync(path.join(OUT, f), JSON.stringify({ step, nodes: out }));
    console.log(f, 'step', step, 'nodes with constraints', Object.keys(out).length);
  }
})();
