// Seeded synthetic graph for perf tests (generated on the fly; never shipped as example data).
export function genGraph(n: number, seed = 1) {
  let a = seed >>> 0;
  const rnd = () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const types = ['feature', 'behavior', 'decision', 'concept'];
  const nodes = Array.from({ length: n }, (_, i) => ({ id: `P${i}`, type: types[i % 4], label: `Node ${i}` }));
  const edges: { source: string; target: string; type: string }[] = [];
  for (let i = 1; i < n; i++) edges.push({ source: `P${Math.max(0, i - 1 - Math.floor(rnd() * 12))}`, target: `P${i}`, type: 'contains' });
  while (edges.length < n * 2.5) {
    const i = Math.floor(rnd() * n), j = Math.max(0, Math.min(n - 1, i + Math.floor((rnd() - 0.5) * 60)));
    if (i !== j) edges.push({ source: `P${i}`, target: `P${j}`, type: 'depends_on' });
  }
  return { nodes, edges };
}
