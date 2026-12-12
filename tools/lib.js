// Shared helpers: seeded rng, graph builder, node constructors.
const crypto = require('crypto');

const rng = (seed) => () => {
  seed |= 0; seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const sha = (s) => crypto.createHash('sha256').update(s).digest('hex');
const title = (s) => s.replace(/\b[a-z]/g, (c) => c.toUpperCase());
const kebab = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-');
const snake = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '_');
const pad = (n, w = 2) => String(n).padStart(w, '0');

class G {
  constructor() { this.n = new Map(); }
  add(o) {
    if (this.n.has(o.id)) throw new Error('dup ' + o.id);
    this.n.set(o.id, o);
    return o;
  }
  link(from, type, ...to) {
    const o = this.n.get(from);
    if (!o) throw new Error('no node ' + from);
    for (const t of to) {
      if (!t || t === from) continue;
      const l = ((o.links ??= {})[type] ??= []);
      if (!l.includes(t)) l.push(t);
    }
  }
  get(id) { return this.n.get(id); }
  get size() { return this.n.size; }
}

const grp = (type, id, t, description) => ({ id, type, title: t, description });
const beh = (id, t, expectation, constraints, verification) => ({
  id, type: 'behavior', title: t, expectation,
  ...(constraints?.length ? { constraints } : {}),
  verification: verification || `npm test -- --grep ${id}`,
});
// contract-shaped node; o = {constraints, verification, category, severity, rationale, ...extra}
const con = (type, id, t, statement, o = {}) => {
  const { constraints, verification, category, severity, rationale, ...extra } = o;
  return {
    id, type, ...(category ? { category } : {}), ...(severity ? { severity } : {}),
    title: t, statement,
    ...(constraints?.length ? { constraints } : {}),
    verification: verification || [`npm test -- --grep ${id}`],
    ...extra,
    ...(rationale ? { metadata: { rationale } } : {}),
  };
};
module.exports = { rng, sha, title, kebab, snake, pad, G, grp, beh, con };
