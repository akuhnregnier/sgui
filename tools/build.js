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
// Graphs with `constraints[]` strings on nodes but no `constrains` edges.
const STRINGS_ONLY = ['07-'];
const stripConstraints = (g, keepStrings) => {
  const was = new Map(); // constrainer -> targets, to keep stripped nodes attached to their group
  for (const n of g.n.values()) { if (!keepStrings) delete n.constraints; if (n.links) { if (n.links.constrains) was.set(n.id, n.links.constrains); delete n.links.constrains; if (!Object.keys(n.links).length) delete n.links; } }
  const touched = new Set(); for (const n of g.n.values()) for (const t of Object.values(n.links || {})) for (const x of t) { touched.add(n.id); touched.add(x); }
  for (const [id, ts] of was) { const par = (t) => [...g.n.values()].find((x) => x.links?.contains?.includes(t))?.id; const grp = ts.map((t) => ['feature', 'layer'].includes(g.get(t)?.type) ? t : par(t)).find(Boolean); if (touched.has(id)) continue; if (grp) g.link(grp, 'contains', id); else if (g.get(ts[0]) && g.get(id).type !== 'domain') g.link(ts[0], 'depends_on', id); }
};
// Per-graph `notes` in the manifest: which constraint cases to select in the UI.
const NOTES = {
  '01-': 'No constraints: no constraints[] and no constrains edges.',
  '02-': 'No constraints: no constraints[] and no constrains edges.',
  '03-': 'Select RECIPES-02: direct (DT-KITCHEN-01, POL-PERF-01), multiple constrainers, direct+layer (DT-KITCHEN-01 also via UI-KIT). IMPORT-01: multi-level contains (POL-A11Y-01 via COOKBOOK>RECIPES>IMPORT) and multi-parent union (POL-PRIV-01 via RECIPES and SHARING). Layer propagation: PLATFORM -> every feature that depends on it (DEC-PLAT-01, POL-SEC-01 on ACCOUNTS-01); DATA/UI-KIT constrainers reach RECIPES-* at distance 2-3; POL-DATA-01 constrains FND-DB-01 inside layer DATA and still reaches RECIPES-01. Select DATA to see the layer itself.',
  '04-': 'Select LEDGER-01: many direct decisions, POL-SOX-01 via LEDGER-PLATFORM, layer propagation from GOVERNANCE (POL-DEP-01, POL-LOG-02; POL-LOG-01 is superseded by POL-LOG-02 and pruned for dependants but stays direct on GOVERNANCE). REPORT-EXPORT-02: multi-level contains (LEDGER-PLATFORM>REPORTING>REPORT-EXPORT) plus multi-parent union (also contained by LEDGER). Select GOVERNANCE for direct layer constrainers.',
  '05-': 'No constraints: no constraints[] and no constrains edges.',
  '06-': 'Design tokens constrain UI contracts (constrains edges), layer propagation: DEC-DS-02 via layer TOKENS onto DS-INPUT (distance 1); constraints[] strings on tokens (select DT-COLOR-01).',
  '07-': 'Only constraints[] strings on nodes (select PIPE-CHECKOUT, PIPE-LINT); no constrains edges, so nothing is inherited or propagated.',
  '08-': 'Mixed: constrains edges, constraints[] strings (DT-GLOBAL-01) and layer propagation (select DATA or UI-KIT: DEC-PLAT-01/02 via PLATFORM).',
  '09-': 'No constraints: no constraints[] and no constrains edges.',
  '10-': 'Sparse large graph with constrains edges, strings and layer propagation (select DEC-UI-01 or DT-GLOBAL-03).',
};
for (const { dir, title, description, root, g } of graphs) {
  if (NO_CONSTRAINTS.some((p) => dir.startsWith(p))) stripConstraints(g);
  else if (STRINGS_ONLY.some((p) => dir.startsWith(p))) stripConstraints(g, true);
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
  manifest.push({ id: dir, file: dir + '.json', title, description, notes: (Object.entries(NOTES).find(([p]) => dir.startsWith(p)) || [])[1] || '', hasConstraints, nodeCount: g.size, edgeCount: edges, nodeTypes: types });
  const linked = new Set(); for (const n of g.n.values()) for (const t of Object.values(n.links || {})) for (const x of t) { linked.add(n.id); linked.add(x); }
  const orphans = [...g.n.keys()].filter((k) => !linked.has(k));
  console.log(`${chk.status === 0 ? 'ok  ' : 'FAIL'} ${dir} nodes=${g.size} edges=${edges} hasConstraints=${hasConstraints}${orphans.length ? ' orphans=' + orphans.join(',') : ''}`);
}
write(path.join(ROOT, 'web/example-graphs/manifest.json'), manifest, 2);
process.exit(bad ? 1 : 0);
