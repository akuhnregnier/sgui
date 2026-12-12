#!/usr/bin/env node
// Regenerates example-graphs/NN-name/ (specgraph dirs), web/example-graphs/*.json bundles and manifest, validating each graph.
const fs = require('fs'), path = require('path'), { createRequire } = require('module'), { spawnSync } = require('child_process');
const REF = process.env.SPECGRAPH_REF || '/tmp/specgraph-ref-sgui';
const req = createRequire(REF + '/');
const Ajv = req('ajv/dist/2020'), addFormats = req('ajv-formats');
const ajv = new Ajv({ strict: false }); addFormats(ajv);
const sch = (f) => JSON.parse(fs.readFileSync(`${REF}/website/static/schemas/${f}.schema.json`));
const vGraph = ajv.compile(sch('graph')), vNode = ajv.compile(sch('node'));
const ROOT = path.join(__dirname, '..'), SCHEMA = 'https://oco-adam.github.io/specgraph/schemas/';
const DIR = { feature: 'features', layer: 'layers', behavior: 'behaviors', decision: 'decisions', domain: 'domains', policy: 'policies', foundation: 'foundations', design_token: 'design_tokens', ui_contract: 'ui_contracts', api_contract: 'api_contracts', data_model: 'data_models', artifact: 'artifacts', equivalence_contract: 'equivalence_contracts', pipeline: 'pipelines' };
const write = (f, o, ind) => { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, JSON.stringify(o, null, ind) + '\n'); };
const graphs = [...require('./small'), ...require('./gen')];
fs.rmSync(path.join(ROOT, 'example-graphs'), { recursive: true, force: true });
fs.rmSync(path.join(ROOT, 'web/example-graphs'), { recursive: true, force: true });
const manifest = []; let bad = 0;
// Graphs that must carry no constraints at all (no `constraints[]`, no `constrains` edges).
const NO_CONSTRAINTS = ['01-', '05-', '09-', '02-'];
const stripConstraints = (g) => {
  const was = new Map(); // constrainer -> targets, to keep stripped nodes attached to their group
  for (const n of g.n.values()) { delete n.constraints; if (n.links) { if (n.links.constrains) was.set(n.id, n.links.constrains); delete n.links.constrains; if (!Object.keys(n.links).length) delete n.links; } }
  const touched = new Set(); for (const n of g.n.values()) for (const t of Object.values(n.links || {})) for (const x of t) { touched.add(n.id); touched.add(x); }
  for (const [id, ts] of was) { const par = (t) => [...g.n.values()].find((x) => x.links?.contains?.includes(t))?.id; const grp = ts.map((t) => ['feature', 'layer'].includes(g.get(t)?.type) ? t : par(t)).find(Boolean); if (touched.has(id)) continue; if (grp) g.link(grp, 'contains', id); else if (g.get(ts[0]) && g.get(id).type !== 'domain') g.link(ts[0], 'depends_on', id); }
};
for (const { dir, title, description, root, g } of graphs) {
  if (NO_CONSTRAINTS.some((p) => dir.startsWith(p))) stripConstraints(g);
  const base = path.join(ROOT, 'example-graphs', dir), nodes = {}, types = {}; let edges = 0, hasConstraints = false;
  const graph = { $schema: SCHEMA + 'graph.schema.json', specgraphVersion: '1.0.0', ...(root ? { root } : {}), nodes: [] };
  for (const n of g.n.values()) {
    const rel = `nodes/${DIR[n.type]}/${n.id}.json`, body = { $schema: SCHEMA + 'node.schema.json', ...n };
    if (!vNode(body)) { console.error(`${dir} ${n.id}: ${ajv.errorsText(vNode.errors)}`); bad++; }
    write(path.join(base, rel), body, 2);
    graph.nodes.push({ id: n.id, path: rel, expectedType: n.type });
    nodes[n.id] = body; types[n.type] = (types[n.type] || 0) + 1;
    for (const t of Object.values(n.links || {})) edges += t.length;
    if (n.constraints?.length || n.links?.constrains?.length) hasConstraints = true;
  }
  if (!vGraph(graph)) { console.error(`${dir} graph.json: ${ajv.errorsText(vGraph.errors)}`); bad++; }
  write(path.join(base, 'graph.json'), graph, 2);
  const chk = spawnSync('node', [`${REF}/graph_check.js`, '--graph', path.join(base, 'graph.json')], { encoding: 'utf8' });
  if (chk.status !== 0) { console.error(chk.stdout + chk.stderr); bad++; }
  write(path.join(ROOT, 'web/example-graphs', dir + '.json'), { graph, nodes });
  manifest.push({ id: dir, file: dir + '.json', title, description, hasConstraints, nodeCount: g.size, edgeCount: edges, nodeTypes: types });
  const linked = new Set(); for (const n of g.n.values()) for (const t of Object.values(n.links || {})) for (const x of t) { linked.add(n.id); linked.add(x); }
  const orphans = [...g.n.keys()].filter((k) => !linked.has(k));
  console.log(`${chk.status === 0 ? 'ok  ' : 'FAIL'} ${dir} nodes=${g.size} edges=${edges} hasConstraints=${hasConstraints}${orphans.length ? ' orphans=' + orphans.join(',') : ''}`);
}
write(path.join(ROOT, 'web/example-graphs/manifest.json'), manifest, 2);
process.exit(bad ? 1 : 0);
