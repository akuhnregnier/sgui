// Runs upstream specgraph MCP query functions on a graph dir and prints JSON.
// usage: node query.mjs <upstream mcp dist dir> <graph dir containing graph.json> [search query...]
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [dist, graphDir, ...queries] = process.argv.slice(2);
const imp = (p) => import(pathToFileURL(path.join(dist, p)).href);
const { loadGraph } = await imp('graph/loader.js');
const q = await imp('graph/query.js');

const abs = path.resolve(graphDir);
const g = await loadGraph(path.dirname(abs), path.basename(abs), { forceReload: true });
const out = { nodes: {}, edges: q.listEdges(g).edges, search: {} };
for (const id of g.nodesById.keys()) {
  const n = g.nodesById.get(id);
  const d = q.listDependencies(g, id);
  const full = q.listDependenciesFull(g, id);
  const eff = q.getEffectiveConstraints(g, id);
  const e = {
    type: n.type,
    deps: d.dependencies.map((x) => x.id),
    missing: d.missing_dependencies,
    depsFull: full.dependency_nodes.map((x) => [x.id, x.depth]),
    ancestors: [...eff.contains_ancestors],
    constraining: eff.constraining_nodes.map((x) => x.id),
  };
  if (n.type === 'feature' || n.type === 'layer') {
    e.group = q.getGroupSubgraph(g, id).children.map((x) => x.id);
  }
  out.nodes[id] = e;
}
for (const s of queries) out.search[s] = q.searchNodes(g, s).nodes.map((x) => x.id);
process.stdout.write(JSON.stringify(out));
