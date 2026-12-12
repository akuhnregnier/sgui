import { test, expect } from '../fixtures';
import { genGraph } from '../graphgen';

// One suite, looped over every variant: all variants share the data-testid contract (see CLAUDE.md).
const VARIANTS = Array.from({ length: 10 }, (_, i) => `v${String(i + 1).padStart(2, '0')}`);

for (const [idx, v] of VARIANTS.entries()) {
  test.describe(v, () => {
    test.beforeEach(async ({ app }) => app.open(v));

    test('loads', async ({ app }) => {
      await expect(app.tid('canvas')).toBeVisible();
      await expect(app.tid('variant-name')).toHaveAttribute('data-variant', v);
      const s = await app.snap();
      expect(s.nodes.length).toBeGreaterThan(0);
      expect(s.overlaps).toBe(0);
      await expect(app.tid('node-count')).toHaveAttribute('data-total', String(s.nodes.length));
    });

    test('arrows switch variants (wrapping) and persist', async ({ app, page }) => {
      const next = VARIANTS[(idx + 1) % 10], prev = VARIANTS[(idx + 9) % 10];
      await app.tid('variant-next').click();
      await expect(app.tid('variant-name')).toHaveAttribute('data-variant', next);
      expect(page.url()).toContain(`#${next}`);
      await app.tid('variant-prev').click();
      await app.tid('variant-prev').click();
      await expect(app.tid('variant-name')).toHaveAttribute('data-variant', prev);
      await page.goto('/'); // no hash: falls back to persisted variant
      await expect(app.tid('variant-name')).toHaveAttribute('data-variant', prev);
    });

    test('graph choice persists across variants and reloads', async ({ app, page }) => {
      const options = await app.tid('graph-select').locator('option').evaluateAll((o) => o.map((x) => (x as HTMLOptionElement).value));
      expect(options.length).toBeGreaterThan(1);
      const other = options[1];
      await app.tid('graph-select').selectOption(other);
      await expect(app.tid('app')).toHaveAttribute('data-graph', other);
      await app.waitStable();
      const total = (await app.snap()).nodes.length;
      await app.tid('variant-next').click();
      await expect(app.tid('graph-select')).toHaveValue(other);
      await app.waitStable();
      expect((await app.snap()).nodes.length).toBe(total);
      await page.reload();
      await expect(app.tid('graph-select')).toHaveValue(other);
    });

    test('theme: auto follows prefers-color-scheme, toggle overrides', async ({ app, page }) => {
      const html = page.locator('html');
      await page.emulateMedia({ colorScheme: 'dark' });
      await expect(html).toHaveAttribute('data-theme', 'dark');
      await page.emulateMedia({ colorScheme: 'light' });
      await expect(html).toHaveAttribute('data-theme', 'light');
      await app.tid('theme-toggle').click();
      await expect(html).toHaveAttribute('data-theme', 'dark');
      await page.emulateMedia({ colorScheme: 'light' }); // override wins over the system theme
      await expect(html).toHaveAttribute('data-theme', 'dark');
      await app.tid('theme-auto').click();
      await expect(html).toHaveAttribute('data-theme', 'light');
    });

    test('select node by click, deselect on background', async ({ app, page }) => {
      const s = await app.snap();
      const n = await app.pick(s);
      await page.mouse.click(n.sx, n.sy);
      await expect(app.tid('selected-node')).toHaveText(n.id);
      expect((await app.snap()).selected).toBe(n.id);
      const box = (await app.tid('canvas').boundingBox())!;
      await page.mouse.click(box.x + box.width - 100, box.y + 8);
      await expect(app.tid('selected-node')).toHaveText('');
    });

    test('drag pulls neighbours along without overlap', async ({ app, page }) => {
      const s = await app.snap();
      const n = await app.pick(s);
      const nb = app.neighbours(s, n.id);
      expect(nb.length).toBeGreaterThan(0);
      const before = Object.fromEntries(s.nodes.map((x) => [x.id, x]));
      await page.mouse.move(n.sx, n.sy);
      await page.mouse.down();
      const dx = n.sx > 700 ? -250 : 250;
      for (let i = 1; i <= 25; i++) {
        await page.mouse.move(n.sx + (dx * i) / 25, n.sy, { steps: 1 });
        await page.waitForTimeout(16);
      }
      const during = await app.snap();
      const d = during.nodes.find((x) => x.id === n.id)!;
      expect(Math.abs(d.sx - (n.sx + dx))).toBeLessThan(2); // follows the pointer
      expect(during.overlaps).toBe(0);
      await page.mouse.up();
      await app.waitStable();
      const after = await app.snap();
      expect(after.overlaps).toBe(0);
      const moved = nb.map((id) => {
        const a = after.nodes.find((x) => x.id === id)!;
        return Math.hypot(a.x - before[id].x, a.y - before[id].y);
      });
      expect(Math.max(...moved), 'some neighbour moved').toBeGreaterThan(15);
    });

    test('filter DSL: by type, invalid input, clear', async ({ app }) => {
      const s = await app.snap();
      const ty = s.nodes[0].type;
      const want = s.nodes.filter((n) => n.type === ty).length;
      await app.setFilter(JSON.stringify({ op: 'type', types: [ty] }));
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      expect((await app.snap()).visibleCount).toBe(want);
      await app.setFilter('{"op":"nope"}');
      await expect(app.tid('filter-error')).not.toHaveText('');
      await app.tid('filter-clear').click();
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(s.nodes.length));
    });

    test('path filter between two nodes', async ({ app }) => {
      const s = await app.snap();
      const [a, b] = s.edges.find(([x, y]) => x !== y)!;
      await app.tid('path-from').selectOption(a);
      await app.tid('path-to').selectOption(b);
      await app.tid('path-shortest').check();
      await app.tid('path-apply').click();
      expect(Number(await app.tid('path-count').textContent())).toBeGreaterThan(0);
      const after = await app.snap();
      const vis = after.nodes.filter((n) => n.visible).map((n) => n.id);
      expect(vis).toEqual(expect.arrayContaining([a, b]));
      expect(vis.length).toBeLessThan(s.nodes.length);
      await expect(app.tid('filter-input')).toHaveValue(/"op":"path"/);
    });

    test('constraints: muted note and no items in a graph without constraints', async ({ app }) => {
      await app.useGraph(false);
      await expect(app.tid('constraints-none')).toBeVisible();
      await expect(app.tid('constraint-item')).toHaveCount(0);
    });

    test('constraints: own + inherited with provenance, source click, highlight, filters', async ({ app, page }) => {
      await app.useGraph(true);
      await expect(app.tid('constraints-none')).toHaveCount(0);
      const total = (await app.snap()).nodes.length;
      await app.tid('constraint-filter-has').click();
      await expect.poll(async () => (await app.snap()).visibleCount).toBeLessThanOrEqual(total);
      const s = await app.snap();
      const box = (await app.tid('canvas').boundingBox())!;
      const inside = (n: { sx: number; sy: number; visible: boolean }) => n.visible && n.sx > box.x + 40 && n.sx < box.x + box.width - 40 && n.sy > box.y + 30 && n.sy < box.y + box.height - 30;
      const ids = s.nodes.filter(inside).map((n) => n.id);
      let own = false, inherited: string | null = null, deep = false;
      for (const id of ids) {
        // fresh position each time: some variants re-layout / re-focus on selection
        const n = (await app.snap()).nodes.find((x) => x.id === id)!;
        if (!inside(n)) continue;
        await page.mouse.click(n.sx, n.sy);
        if ((await app.snap()).selected !== n.id) continue;
        const items = app.tid('constraint-item');
        for (let k = 0; k < (await items.count()); k++) {
          const it = items.nth(k);
          if ((await it.getAttribute('data-inherited')) === 'false') own = true;
          else {
            inherited ??= n.id;
            const path = it.getByTestId('constraint-path');
            if ((await path.count()) && ((await path.textContent()) ?? '').split('\u2192').length >= 3) deep = true;
          }
        }
        if (own && inherited && deep) break;
      }
      expect(own || inherited, 'some constraint found').toBeTruthy();
      expect(inherited, 'an inherited constraint').toBeTruthy();
      expect(deep, 'multi-level propagation path').toBe(true);
      // select a node with an inherited constraint, then jump to its source
      const n = (await app.snap()).nodes.find((x) => x.id === inherited)!;
      await page.mouse.click(n.sx, n.sy);
      const item = app.tid('constraint-item').and(page.locator('[data-inherited=true]')).first();
      const src = (await item.getAttribute('data-source'))!;
      await app.tid('constraint-highlight').check();
      await item.getByTestId('constraint-source').click();
      await expect(app.tid('selected-node')).toHaveText(src);
      await app.tid('constraint-highlight').uncheck();
      await app.tid('constraint-filter-by').click();
      await expect.poll(async () => (await app.snap()).visibleCount).toBeLessThan(total);
    });

    test('constraints: layer-sourced origin on graph 03, manifest notes shown', async ({ app }) => {
      await app.useGraph('03');
      await expect(app.tid('graph-notes')).not.toHaveText('');
      const id = await app.findNodeWith('[data-testid=constraint-item][data-origin=layer]');
      expect(id, 'a node with a layer-sourced constraint').toBeTruthy();
      const item = app.tid('constraint-item').and(app.page.locator('[data-origin=layer]')).first();
      await expect(item).toHaveAttribute('data-layer', /.+/);
      await expect(item).toContainText('via layer');
      await expect(item.getByTestId('constraint-path')).toBeVisible();
    });

    test('LLM filter (mocked /api/llm)', async ({ app, mockLlm }) => {
      const s = await app.snap();
      const ty = s.nodes[0].type;
      const want = s.nodes.filter((n) => n.type === ty).length;
      mockLlm.reply({ op: 'type', types: [ty] });
      await app.tid('llm-input').fill(`only ${ty} nodes`);
      await app.tid('llm-run').click();
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      await expect(app.tid('filter-input')).toHaveValue(new RegExp(ty));
      expect(mockLlm.requests.length).toBe(1);
      expect(mockLlm.requests[0]).toContain(`only ${ty} nodes`);
    });
  });
}

// Perf regression (one parametrised test, not per variant): loading a big graph must not block the main thread
// (layout settles incrementally) and dragging a node must keep frames flowing. Thresholds are generous because
// the e2e demo is a debug build; the old synchronous settle blocked for seconds there. `gen` graphs are generated
// on the fly (seeded) and served through route interception; 0 = the largest manifest graph.
for (const gen of [0, 1000, 5000]) {
  test(`perf: ${gen || 'largest example'} graph stays responsive while loading and dragging`, async ({ app, page }) => {
    test.setTimeout(120_000);
    let graph = '';
    if (gen) {
      graph = 'gen';
      await page.route('**/example-graphs/manifest.json', (r) => r.fulfill({ json: [{ id: 'gen', file: 'gen.json', title: 'gen' }] }));
      await page.route('**/example-graphs/gen.json', (r) => r.fulfill({ json: genGraph(gen) }));
    } else {
      const m = await (await page.request.get('/example-graphs/manifest.json')).json();
      graph = (Array.isArray(m) ? m : m.graphs).sort((a: any, b: any) => b.nodeCount - a.nodeCount)[0].id;
    }
    await page.addInitScript((g) => {
      localStorage.setItem('sgui-demo', JSON.stringify({ variant: 'v01', graph: g }));
      const w = window as any;
      w.__long = [];
      w.__frames = [];
      new PerformanceObserver((l) => { for (const e of l.getEntries()) w.__long.push(e.duration); }).observe({ entryTypes: ['longtask'] });
      let last = 0;
      const f = (t: number) => { if (last) w.__frames.push(t - last); last = t; requestAnimationFrame(f); };
      requestAnimationFrame(f);
    }, graph);
    await page.goto('/#v01');
    await expect(app.tid('node-count')).toHaveAttribute('data-ready', 'true');
    await page.waitForTimeout(3000); // layout keeps settling in time slices; no snapshot() here (it is heavy)
    const longest = await page.evaluate(() => Math.max(0, ...(window as any).__long));
    expect(longest, 'longest main-thread block while loading (ms)').toBeLessThan(500);

    // Drag a well-connected node while the rest of the layout may still be cooling.
    const s = await app.snap();
    const n = await app.pick(s, 2);
    const mark = await page.evaluate(() => (window as any).__frames.length);
    await page.mouse.move(n.sx, n.sy);
    await page.mouse.down();
    for (let i = 0; i < 60; i++) await page.mouse.move(n.sx + 120 * Math.sin(i / 6), n.sy + 80 * Math.cos(i / 6));
    await page.mouse.up();
    const frames: number[] = (await page.evaluate((m) => (window as any).__frames.slice(m), mark)).sort((a: number, b: number) => a - b);
    expect(frames.length).toBeGreaterThan(10);
    const p50 = frames[Math.floor(frames.length / 2)], p95 = frames[Math.floor(frames.length * 0.95)];
    console.log(`perf ${gen || 'graph10'}: load block ${Math.round(longest)}ms, drag frame p50 ${p50.toFixed(1)}ms p95 ${p95.toFixed(1)}ms`);
    expect(p50, 'median drag frame (ms)').toBeLessThan(100);
    expect(p95, 'p95 drag frame (ms)').toBeLessThan(400);
  });
}
