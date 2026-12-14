import { test, expect, MODES, OWN_SPECGRAPH, manifest, type App, type Snap } from '../fixtures';
import { genGraph } from '../graphgen';

// Perf thresholds are tuned on a laptop; CI (shared runners) sets SGUI_E2E_PERF_SLACK=2 to scale them (default 1 = unchanged).
const PERF_SLACK = Number(process.env.SGUI_E2E_PERF_SLACK ?? 1);

// One suite, run in every mode (inspector, radial, hierarchical): the modes share the whole UI and the data-testid contract
// (see CLAUDE.md). Every test serves an example graph as a project through the real `sgui serve`.

/** Select a node by id through the search palette (deterministic, independent of the layout). */
async function select(app: App, id: string) {
  await app.page.keyboard.press('Control+k');
  await app.tid('search-input').fill(id);
  await app.page.keyboard.press('Enter');
  await expect(app.tid('selected-node')).toHaveText(id);
}

/** Transitive closure over `types` along `from -> to` (forward) or the reverse, as in the bottom bar. */
function closure(edges: [string, string, string][], start: string, types: string[], forward: boolean) {
  const seen = new Set([start]);
  const q = [start];
  while (q.length) {
    const u = q.shift()!;
    for (const [a, b, t] of edges) {
      if (!types.includes(t)) continue;
      const [x, y] = forward ? [a, b] : [b, a];
      if (x === u && !seen.has(y)) { seen.add(y); q.push(y); }
    }
  }
  seen.delete(start);
  return seen;
}
/** Number of BFS layers of `closure` (rows a no-limit slider must produce in that direction). */
function layers(edges: [string, string, string][], start: string, types: string[], forward: boolean) {
  let layer = [start], n = 0; const seen = new Set(layer);
  for (;;) {
    const next: string[] = [];
    for (const u of layer) for (const [a, b, t] of edges) {
      const [x, y] = forward ? [a, b] : [b, a];
      if (types.includes(t) && x === u && !seen.has(y)) { seen.add(y); next.push(y); }
    }
    if (!next.length) return n;
    n++; layer = next;
  }
}
/** Edge types of the default ancestors/descendants (bottom bar, hierarchical mode) in the example graphs. */
const HIER_TYPES = ['contains', 'depends_on'];

/** The layout matches `mode` (single source: the snapshot `layout` field is `Mode::layout` of the mode, "force" while nothing is selected in a fixed mode).
 * Radial: selection in the centre, every visible node exactly on a depth ring. Hierarchical: selection at the origin, visible set = the
 * selection + ancestors above (<= up hops) + descendants below (<= down hops) [+ siblings on its row], every node exactly on a row. */
async function expectModeLayout(app: App, mode: string) {
  await app.waitStable();
  const s = await app.snap();
  expect(s.mode).toBe(mode);
  await expect(app.tid('app')).toHaveAttribute('data-mode', mode);
  if (mode === 'inspector' || !s.selected) {
    expect(s.layout).toBe('force');
    expect(s.centre).toBeNull();
    expect(s.rings).toBe(0);
    expect(s.rowYs).toEqual([]);
    return;
  }
  expect(s.layout).toBe(mode);
  expect(s.centre).toBe(s.selected);
  const c = s.nodes.find((n) => n.id === s.selected)!;
  expect(Math.hypot(c.x, c.y)).toBeLessThan(1e-6);
  const others = s.nodes.filter((n) => n.visible && n.id !== s.selected);
  if (mode === 'radial') {
    for (const n of others) {
      const d = Math.hypot(n.x, n.y);
      expect(s.ringRadii.some((r) => Math.abs(r - d) < 1e-6), `${n.id} at ${d} on a ring of ${s.ringRadii}`).toBe(true);
    }
    return;
  }
  expect(s.rings).toBe(0);
  for (const n of s.nodes.filter((n) => n.visible)) {
    expect(s.rowYs.some((y) => Math.abs(y - n.y) < 1e-6), `${n.id} at y=${n.y} on a row of ${s.rowYs}`).toBe(true);
  }
  const lim = (v: string) => (Number(v) >= 11 ? Infinity : Number(v)); // slider step 11 = all (no limit)
  const up = lim(await app.tid('hier-up').inputValue()), down = lim(await app.tid('hier-down').inputValue());
  const sib = await app.tid('hier-siblings').isChecked();
  const anc = new Map<string, number>(), desc = new Map<string, number>();
  // direct parents (siblings join even with 0 ancestor rows)
  const parents = new Set<string>(s.edges.filter(([, b, ty]) => b === s.selected && HIER_TYPES.includes(ty)).map(([a]) => a));
  for (const [forward, out, max] of [[false, anc, up], [true, desc, down]] as const) {
    let layer = [s.selected]; const seen = new Set(layer);
    for (let d = 1; d <= max && layer.length; d++) {
      const next: string[] = [];
      for (const u of layer) for (const [a, b, ty] of s.edges) {
        const [x, y] = forward ? [a, b] : [b, a];
        if (HIER_TYPES.includes(ty) && x === u && !seen.has(y)) { seen.add(y); out.set(y, d); next.push(y); }
      }
      layer = next;
    }
  }
  const expected = new Set<string>([s.selected, ...anc.keys(), ...desc.keys()]);
  if (sib) for (const p of parents) for (const [a, b, ty] of s.edges) if (a === p && HIER_TYPES.includes(ty)) expected.add(b);
  expect(new Set(s.nodes.filter((n) => n.visible).map((n) => n.id))).toEqual(expected);
  for (const n of others) {
    if (anc.has(n.id)) expect(n.y, `${n.id} (ancestor) above`).toBeLessThan(0);
    else if (desc.has(n.id)) expect(n.y, `${n.id} (descendant) below`).toBeGreaterThan(0);
    else expect(n.y, `${n.id} (sibling) on the selected row`).toBeCloseTo(0, 6);
  }
}
const hood = (app: App, s: Snap, id: string) => new Set([id, ...app.neighbours(s, id)]);

for (const mode of MODES) {
  test.describe(mode, () => {
    test.beforeEach(async ({ app }) => app.open(undefined, mode));

    test('loads', async ({ app }) => {
      await expect(app.tid('canvas')).toBeVisible();
      await expect(app.tid('app')).toHaveAttribute('data-mode', mode);
      const s = await app.snap();
      expect(s.nodes.length).toBeGreaterThan(0);
      expect(s.overlaps).toBe(0);
      await expect(app.tid('node-count')).toHaveAttribute('data-total', String(s.nodes.length));
      await expect(app.tid('mode-toggle')).toHaveAttribute('data-mode', mode);
      await expect(app.tid(`mode-${mode}`)).toHaveAttribute('aria-pressed', 'true');
    });

    test('params panel: physics params only in the inspector; arrow size redraws without moving a node', async ({ app, page }) => {
      await app.expand('params');
      const FIXED = ['arrow_size', 'link_distance', 'node_radius', 'padding'];
      const ALL = [...FIXED, 'alpha_decay', 'center_strength', 'charge', 'collide', 'drag_coupling', 'drag_distance', 'link_strength', 'velocity_decay'];
      const ids = async () => (await page.locator('[data-testid^=param-]').evaluateAll((els) => els.map((e) => e.getAttribute('data-testid')!.slice(6)))).sort();
      expect(await ids()).toEqual((mode === 'inspector' ? ALL : FIXED).sort());
      await expect(app.tid('panel-params')).toHaveCount(1);
      await expect(app.tid('params-reset')).toBeVisible();
      if (mode !== 'inspector') {
        const s0 = await app.snap();
        await select(app, (await app.pick(s0, 2)).id);
        await app.waitStable();
      }
      const before = await app.snap();
      const grab = () => app.tid('canvas').evaluate((c: HTMLCanvasElement) => c.toDataURL());
      const img0 = await grab();
      await app.tid('param-arrow_size').evaluate((el: HTMLInputElement) => { el.value = '40'; el.dispatchEvent(new Event('input', { bubbles: true })); });
      await expect.poll(grab).not.toBe(img0);
      await app.waitStable();
      const after = await app.snap();
      if (mode !== 'inspector') {
        expect(after.nodes.map((n) => [n.id, n.x, n.y])).toEqual(before.nodes.map((n) => [n.id, n.x, n.y]));
      }
      await app.tid('params-reset').click();
      await expect(app.tid('param-arrow_size')).toHaveValue('10');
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

    test('click selects a node and shows its details in the right sidebar; schema/raw JSON hidden; background deselects', async ({ app, page }) => {
      const s = await app.snap();
      const n = await app.pick(s);
      await page.mouse.click(n.sx, n.sy);
      await expect(app.tid('selected-node')).toHaveText(n.id);
      expect((await app.snap()).selected).toBe(n.id);
      await expect(app.tid('details-empty')).toHaveCount(0);
      await expect(app.tid('selected-title')).not.toHaveText('');
      await expect(app.tid('selected-type')).toBeVisible();
      await expect(app.tid('sidebar-right').getByTestId('selected-node')).toBeVisible();
      await expect(app.tid('selected-json')).toHaveCount(0);
      await expect(app.tid('sidebar-right')).not.toContainText('$schema');
      const out = app.neighbours(s, n.id).length;
      expect(out).toBeGreaterThan(0);
      expect(await app.tid('link-item').count()).toBeGreaterThan(0);
      await expect(app.tid('links-out').or(app.tid('links-in')).getByTestId('link-group').first()).toHaveAttribute('data-edge-type', /.+/);
      await expect(app.tid('sidebar-right')).not.toContainText(/Links (in|out)/);
      const box = (await app.tid('canvas').boundingBox())!;
      await page.mouse.click(box.x + box.width - 100, box.y + 8);
      await expect(app.tid('selected-node')).toHaveText('');
      await expect(app.tid('details-empty')).toBeVisible();
    });

    test('links in the details are clickable and select the neighbour', async ({ app }) => {
      const s = await app.snap();
      const n = await app.pick(s, 2);
      await select(app, n.id);
      const first = app.tid('link-item').and(app.page.locator(':not([disabled])')).first();
      const target = (await first.getAttribute('data-id'))!;
      await first.click();
      await expect(app.tid('selected-node')).toHaveText(target);
    });

    test('drag pulls neighbours along without overlap (inspector only: the other layouts are fixed, see below)', async ({ app, page }) => {
      test.skip(mode !== 'inspector');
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

    test('legend: every node type with colour and a distinct shape, same glyphs on the canvas', async ({ app, page }) => {
      const s = await app.snap();
      const types = [...new Set(s.nodes.map((n) => n.type))];
      const items = app.tid('legend-item');
      await expect(items).toHaveCount(types.length);
      const rows = await items.evaluateAll((l) => l.map((e) => ({ type: e.getAttribute('data-type')!, shape: e.getAttribute('data-shape')!, color: e.getAttribute('data-color')! })));
      expect(rows.map((r) => r.type).sort()).toEqual(types.sort());
      expect(new Set(rows.map((r) => r.shape)).size, 'distinct shapes').toBe(types.length);
      expect(new Set(rows.map((r) => r.color)).size, 'distinct colours (8-colour palette)').toBe(Math.min(types.length, 8));
      for (const n of s.nodes) expect(n.shape, `canvas shape of ${n.type}`).toBe(rows.find((r) => r.type === n.type)!.shape);
      // each legend glyph is rendered with the same shape
      for (const r of rows) await expect(items.filter({ has: page.locator(`svg[data-shape="${r.shape}"]`) })).toHaveCount(1);
      // colours follow the theme and stay distinct in dark
      await app.tid('theme-toggle').click();
      const dark = await items.evaluateAll((l) => l.map((e) => e.getAttribute('data-color')));
      expect(new Set(dark).size).toBe(Math.min(types.length, 8));
    });

    test('bundling: on by default, cached after settle, toggles off and on', async ({ app }) => {
      await expect(app.tid('bundle-toggle')).toHaveAttribute('aria-pressed', 'true');
      await expect.poll(async () => (await app.snap()).bundled).toBe(true);
      await app.tid('bundle-toggle').click();
      await expect(app.tid('bundle-toggle')).toHaveAttribute('aria-pressed', 'false');
      expect((await app.snap()).bundled).toBe(false);
      await app.tid('bundle-toggle').click();
      await expect.poll(async () => (await app.snap()).bundled).toBe(true);
    });

    test('depth filter: disabled without selection; limits to N hops AND other filters (hierarchical has its own up/down controls instead)', async ({ app }) => {
      test.skip(mode === 'hierarchical');
      const slider = app.tid('depth-slider');
      await expect(slider).toBeDisabled();
      const s = await app.snap();
      const n = await app.pick(s, 3);
      await select(app, n.id);
      await expect(slider).toBeEnabled();
      // leftmost = 1 hop, rightmost = no limit (data-depth 0)
      await expect(slider).toHaveAttribute('min', '1');
      const max = Number(await slider.getAttribute('max'));
      const setDepth = (d: number) => slider.evaluate((el: HTMLInputElement, v) => { el.value = String(v); el.dispatchEvent(new Event('input', { bubbles: true })); }, d);
      await setDepth(1);
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(hood(app, s, n.id).size));
      // AND with a type filter (the selected node's own type, so the selection survives): within 1 hop AND that type
      const ty = s.nodes.find((x) => x.id === n.id)!.type;
      await app.setFilter(JSON.stringify({ op: 'type', types: [ty] }));
      const want = [...hood(app, s, n.id)].filter((id) => s.nodes.find((x) => x.id === id)!.type === ty).length;
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      await app.tid('filter-clear').click();
      await setDepth(max);
      await expect(app.tid('depth-value')).toHaveAttribute('data-depth', '0');
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(s.nodes.length));
      await setDepth(1);
      await expect(app.tid('depth-value')).toHaveAttribute('data-depth', '1');
      await setDepth(max);
      // deselecting disables it again
      const box = (await app.tid('canvas').boundingBox())!;
      await app.page.mouse.click(box.x + box.width - 100, box.y + 8);
      await expect(slider).toBeDisabled();
    });

    test('search: Ctrl+K and the button open a ranked fuzzy search (id > title > description); select, centre, filter', async ({ app, page }) => {
      await app.tid('search-button').click();
      await expect(app.tid('search-modal')).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(app.tid('search-modal')).toBeHidden();
      await page.keyboard.press('Control+k');
      await expect(app.tid('search-modal')).toBeVisible();
      await expect(app.tid('search-input')).toBeFocused();
      // id match wins
      await app.tid('search-input').fill('RECIPES-02');
      await expect(app.tid('search-result').first()).toHaveAttribute('data-id', 'RECIPES-02');
      // title (View Recipe) finds it too
      await app.tid('search-input').fill('view recipe');
      await expect(app.tid('search-result').filter({ has: page.locator('text=RECIPES-02') })).toHaveCount(1);
      // description fallback: "ingredients and steps in order" is only in the expectation text
      await app.tid('search-input').fill('ingredients steps in order');
      await expect(app.tid('search-result').filter({ has: page.locator('text=RECIPES-02') })).toHaveCount(1);
      // select + centre
      await app.tid('search-result').filter({ has: page.locator('text=RECIPES-02') }).click();
      await expect(app.tid('search-modal')).toBeHidden();
      await expect(app.tid('selected-node')).toHaveText('RECIPES-02');
      // filter graph to matches
      const total = (await app.snap()).nodes.length;
      await page.keyboard.press('Control+k');
      await app.tid('search-input').fill('policy');
      await app.tid('search-filter-toggle').check();
      const count = Number((await app.tid('search-count').textContent())!.split(' ')[0]);
      expect(count).toBeGreaterThan(0);
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(count));
      await expect(app.tid('search-chip')).toBeVisible();
      await page.keyboard.press('Escape');
      await app.tid('search-clear').click();
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(total));
      await expect(app.tid('search-chip')).toBeHidden();
    });

    test('search centres the chosen node on the canvas', async ({ app }) => {
      const s = await app.snap();
      const far = s.nodes.reduce((a, b) => (Math.hypot(b.sx - 700, b.sy - 450) > Math.hypot(a.sx - 700, a.sy - 450) ? b : a));
      await select(app, far.id);
      await app.waitStable();
      const box = (await app.tid('canvas').boundingBox())!;
      const c = (await app.snap()).nodes.find((n) => n.id === far.id)!;
      if (mode === 'inspector') {
        expect(Math.abs(c.sx - (box.x + box.width / 2))).toBeLessThan(5);
        expect(Math.abs(c.sy - (box.y + box.height / 2))).toBeLessThan(5);
      } else {
        expect(c.sx).toBeGreaterThan(box.x);
        expect(c.sx).toBeLessThan(box.x + box.width);
      }
    });

    test('panels, sidebars, legend and bottom bar collapse and remember their state', async ({ app, page }) => {
      await expect(app.tid('filter-input')).toBeVisible();
      await app.tid('panel-toggle-filter').click();
      await expect(app.tid('filter-input')).toBeHidden();
      await app.tid('sidebar-toggle-right').click();
      await expect(app.tid('sidebar-right')).toHaveAttribute('data-collapsed', 'true');
      await app.tid('panel-toggle-legend').click();
      await expect(app.tid('legend')).toBeHidden();
      await page.reload();
      await app.waitStable();
      await expect(app.tid('filter-input')).toBeHidden();
      await expect(app.tid('sidebar-right')).toHaveAttribute('data-collapsed', 'true');
      await expect(app.tid('legend')).toBeHidden();
      await app.tid('panel-toggle-filter').click();
      await expect(app.tid('filter-input')).toBeVisible();
      await app.tid('sidebar-toggle-left').click();
      await expect(app.tid('sidebar-left')).toHaveAttribute('data-collapsed', 'true');
      await app.tid('sidebar-toggle-left').click();
      await expect(app.tid('filter-input')).toBeVisible();
    });

    test('bottom bar: three states (collapsed, normal, maximised)', async ({ app }) => {
      const bar = app.tid('bottom-bar');
      const h = async () => (await bar.boundingBox())!.height;
      await expect(bar).toHaveAttribute('data-state', 'mid');
      const mid = await h();
      await app.tid('bottom-max').click();
      await expect(bar).toHaveAttribute('data-state', 'max');
      const max = await h();
      await app.tid('bottom-max').click();
      await app.tid('bottom-toggle').click();
      await expect(bar).toHaveAttribute('data-state', 'min');
      const min = await h();
      expect(min).toBeLessThan(mid);
      expect(mid).toBeLessThan(max);
      await app.page.reload();
      await expect(bar).toHaveAttribute('data-state', 'min'); // remembered
      await app.tid('bottom-toggle').click();
      await expect(bar).toHaveAttribute('data-state', 'mid');
    });

    test('bottom bar: ancestors/descendants over contains+depends_on, clickable, edge types selectable', async ({ app }) => {
      const s = await app.snap();
      const types = ['contains', 'depends_on'];
      // a node with both ancestors and descendants
      const id = s.nodes.map((n) => n.id).find((x) => closure(s.edges, x, types, false).size > 0 && closure(s.edges, x, types, true).size > 0)!;
      expect(id).toBeTruthy();
      await select(app, id);
      const anc = closure(s.edges, id, types, false), desc = closure(s.edges, id, types, true);
      await expect(app.tid('sandwich-ancestors-count')).toHaveText(String(anc.size));
      await expect(app.tid('sandwich-descendants-count')).toHaveText(String(desc.size));
      // only contains: counts follow the selector
      await app.tid('sandwich-types').locator('summary').click();
      await app.tid('sandwich-type').and(app.page.locator('[data-type=depends_on]')).uncheck();
      await expect(app.tid('sandwich-descendants-count')).toHaveText(String(closure(s.edges, id, ['contains'], true).size));
      await app.tid('sandwich-type').and(app.page.locator('[data-type=depends_on]')).check();
      await expect(app.tid('sandwich-descendants-count')).toHaveText(String(desc.size));
      await app.tid('sandwich-types').locator('summary').click(); // close the menu
      // clicking an item selects it
      const item = app.tid('sandwich-descendants').getByTestId('sandwich-item').filter({ hasNot: app.page.locator('[disabled]') }).first();
      const target = (await item.getAttribute('data-id'))!;
      await item.click();
      await expect(app.tid('selected-node')).toHaveText(target);
      await expectModeLayout(app, mode);
    });

    test('the mode owns the layout: clicking bottom-bar items (and links) never leaves the mode\'s layout', async ({ app }) => {
      const s = await app.snap();
      const types = ['contains', 'depends_on'];
      const id = s.nodes.map((n) => n.id).find((x) => closure(s.edges, x, types, false).size > 1 && closure(s.edges, x, types, true).size > 1)!;
      await select(app, id);
      await expectModeLayout(app, mode);
      // a held click on a canvas node (root cause of the layout drifting off the rings in radial: it started a drag simulation)
      const other = (await app.clickable(await app.snap(), 90)).find((n) => n.id !== id)!;
      await app.page.mouse.move(other.sx, other.sy);
      await app.page.mouse.down();
      await app.page.waitForTimeout(300);
      await app.page.mouse.up();
      await expectModeLayout(app, mode);
      await select(app, id);
      for (const col of ['sandwich-ancestors', 'sandwich-descendants', 'sandwich-ancestors', 'sandwich-descendants']) {
        const item = app.tid(col).getByTestId('sandwich-item').and(app.page.locator(':not([disabled])')).first();
        const target = (await item.getAttribute('data-id'))!;
        await item.click();
        await expect(app.tid('selected-node')).toHaveText(target);
        await expectModeLayout(app, mode);
        // the panel follows the new selection; go back where we were
        await select(app, id);
        await expectModeLayout(app, mode);
      }
    });

    test('every selection source keeps the layout on the mode (canvas, search, link, bottom bar, constraint source, path filter, background, mode round trip)', async ({ app, page }) => {
      await app.useGraph('03', mode);
      const s0 = await app.snap();
      const id = s0.nodes.map((n) => n.id).find((x) => closure(s0.edges, x, HIER_TYPES, false).size > 1 && closure(s0.edges, x, HIER_TYPES, true).size > 1)!;
      expect(id).toBeTruthy();
      const check = () => expectModeLayout(app, mode);
      // search
      await select(app, id);
      await check();
      // canvas click on a visible node (fresh positions: the click re-lays out)
      const other = (await app.clickable(await app.snap(), 90)).find((n) => n.id !== id)!;
      await page.mouse.click(other.sx, other.sy);
      await expect(app.tid('selected-node')).toHaveText(other.id);
      await check();
      // link item in the details
      await select(app, id);
      const link = app.tid('link-item').and(page.locator(':not([disabled])')).first();
      const lt = (await link.getAttribute('data-id'))!;
      await link.click();
      await expect(app.tid('selected-node')).toHaveText(lt);
      await check();
      // bottom bar, both columns
      for (const col of ['sandwich-ancestors', 'sandwich-descendants']) {
        await select(app, id);
        const item = app.tid(col).getByTestId('sandwich-item').and(page.locator(':not([disabled])')).first();
        const t = (await item.getAttribute('data-id'))!;
        await item.click();
        await expect(app.tid('selected-node')).toHaveText(t);
        await check();
      }
      // constraint source click, with the highlight on
      let found = false;
      for (const n of s0.nodes) {
        await select(app, n.id);
        const it = app.tid('constraint-item').and(page.locator('[data-inherited=true]')).first();
        if (!(await it.count())) continue;
        const src = (await it.getAttribute('data-source'))!;
        await app.tid('constraint-highlight').check();
        await it.getByTestId('constraint-source').click();
        await expect(app.tid('selected-node')).toHaveText(src);
        await check();
        await app.tid('constraint-highlight').uncheck();
        found = true;
        break;
      }
      expect(found, 'a node with an inherited constraint').toBe(true);
      // path filter with a selection (the selection may be dropped; the layout still follows the mode)
      await select(app, id);
      await app.expand('paths');
      const [a, b] = s0.edges.find(([x, y]) => x !== y && (x === id || y === id))!;
      await app.tid('path-from').selectOption(a);
      await app.tid('path-to').selectOption(b);
      await app.tid('path-apply').click();
      await app.waitStable();
      const sp = await app.snap();
      expect(sp.layout).toBe(mode !== 'inspector' && sp.selected ? mode : 'force');
      await app.tid('filter-clear').click();
      await select(app, id);
      await check();
      // background click clears the selection: force layout again
      await app.tid('canvas').click({ position: { x: 4, y: 4 } });
      await check();
      expect((await app.snap()).selected).toBeNull();
      // mode round trip with a selection
      await select(app, id);
      for (const m of MODES) {
        await app.setMode(m);
        await expectModeLayout(app, m);
        await app.setMode(mode);
        await check();
      }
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
      await app.expand('paths');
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
      await app.expand('filter');
      await expect(app.tid('filter-input')).toHaveValue(/"op":"path"/);
    });

    test('constraints: muted note and no items in a graph without constraints', async ({ app }) => {
      await app.useGraph(false, mode);
      await expect(app.tid('constraints-none')).toBeVisible();
      await expect(app.tid('constraint-item')).toHaveCount(0);
    });

    test('constraints: own + inherited with provenance, source click, highlight, filters', async ({ app, page }) => {
      await app.useGraph(true, mode);
      await expect(app.tid('constraints-none')).toHaveCount(0);
      const total = (await app.snap()).nodes.length;
      await app.tid('constraint-filter-has').click();
      await expect.poll(async () => (await app.snap()).visibleCount).toBeLessThanOrEqual(total);
      let own = false, inherited: string | null = null, deep = false;
      for (const id of (await app.clickable(await app.snap())).map((n) => n.id)) {
        // fresh position each time: radial mode re-lays out on selection
        const n = (await app.clickable(await app.snap())).find((x) => x.id === id);
        if (!n) continue;
        await page.mouse.click(n.sx, n.sy);
        if ((await app.snap()).selected !== n.id) continue;
        const items = app.tid('constraint-item');
        for (let k = 0; k < (await items.count()); k++) {
          const it = items.nth(k);
          if ((await it.getAttribute('data-inherited')) === 'false') own = true;
          else {
            inherited ??= n.id;
            const path = it.getByTestId('constraint-path');
            if ((await path.count()) && ((await path.textContent()) ?? '').split('→').length >= 3) deep = true;
          }
        }
        if (own && inherited && deep) break;
      }
      expect(own || inherited, 'some constraint found').toBeTruthy();
      expect(inherited, 'an inherited constraint').toBeTruthy();
      expect(deep, 'multi-level propagation path').toBe(true);
      await select(app, inherited!);
      const item = app.tid('constraint-item').and(page.locator('[data-inherited=true]')).first();
      const src = (await item.getAttribute('data-source'))!;
      await app.tid('constraint-highlight').check();
      await item.getByTestId('constraint-source').click();
      await expect(app.tid('selected-node')).toHaveText(src);
      await app.tid('constraint-highlight').uncheck();
      await app.tid('constraint-filter-by').click();
      await expect.poll(async () => (await app.snap()).visibleCount).toBeLessThan(total);
    });

    test('constraints: layer-sourced origin on graph 03', async ({ app }) => {
      await app.useGraph('03', mode);
      const id = await app.findNodeWith('[data-testid=constraint-item][data-origin=layer]');
      expect(id, 'a node with a layer-sourced constraint').toBeTruthy();
      const item = app.tid('constraint-item').and(app.page.locator('[data-origin=layer]')).first();
      await expect(item).toHaveAttribute('data-layer', /.+/);
      await expect(item).toContainText('via layer');
      await expect(item.getByTestId('constraint-path')).toBeVisible();
    });

    test('LLM filter (mocked /api/llm): applied at once into the filter box, model shown, clear', async ({ app, mockLlm }) => {
      await app.expand('llm');
      const s = await app.snap();
      const ty = s.nodes[0].type;
      const want = s.nodes.filter((n) => n.type === ty).length;
      mockLlm.reply({ op: 'type', types: [ty] });
      await app.tid('llm-input').fill(`only ${ty} nodes`);
      await app.tid('llm-run').click();
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      await expect(app.tid('filter-input')).toHaveValue(new RegExp(ty));
      await expect(app.tid('llm-status')).toHaveAttribute('data-state', 'done');
      await expect(app.tid('llm-status')).toContainText('1/3');
      await expect(app.tid('llm-model')).toHaveText('mock-model');
      expect(mockLlm.requests.length).toBe(1);
      expect(mockLlm.requests[0]).toContain(`only ${ty} nodes`);
      expect(JSON.parse(mockLlm.requests[0]).messages[0].role).toBe('user');
      await app.tid('llm-clear').click();
      await expect(app.tid('llm-input')).toHaveValue('');
      await expect(app.tid('llm-status')).toHaveAttribute('data-state', 'idle');
    });

    test('LLM filter: an invalid first reply is repaired with the error fed back', async ({ app, mockLlm }) => {
      await app.expand('llm');
      const s = await app.snap();
      const ty = s.nodes[0].type;
      const want = s.nodes.filter((n) => n.type === ty).length;
      mockLlm.script(['{"op":"nope"}']);
      mockLlm.reply({ op: 'type', types: [ty] });
      await app.tid('llm-input').fill(`only ${ty} nodes`);
      await app.tid('llm-run').click();
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      await expect(app.tid('llm-status')).toContainText('2/3');
      expect(mockLlm.requests.length).toBe(2);
      const second = JSON.parse(mockLlm.requests[1]).messages;
      expect(second.map((m: { role: string }) => m.role)).toEqual(['user', 'assistant', 'user']);
      expect(second[1].content).toContain('nope');
      expect(second[2].content).toContain('problems');
    });

    test('LLM filter: failure shows the errors and keeps the current filter', async ({ app, mockLlm }) => {
      await app.expand('llm');
      const s = await app.snap();
      mockLlm.script(['{"op":"nope"}', '{"op":"nope"}', '{"op":"nope"}']);
      await app.tid('llm-input').fill('whatever');
      await app.tid('llm-run').click();
      await expect(app.tid('llm-status')).toHaveAttribute('data-state', 'failed');
      await expect(app.tid('llm-status')).toContainText('3 attempt');
      await expect(app.tid('llm-error')).not.toHaveText('');
      expect(mockLlm.requests.length).toBe(3);
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(s.nodes.length));
      // a transport failure fails at once
      mockLlm.fail('provider down');
      await app.tid('llm-run').click();
      await expect(app.tid('llm-error')).toHaveText('provider down');
      expect(mockLlm.requests.length).toBe(4);
    });

    test('filter box: hand edits re-apply on change; invalid JSON keeps the last good filter', async ({ app }) => {
      const s = await app.snap();
      const ty = s.nodes[0].type;
      const want = s.nodes.filter((n) => n.type === ty).length;
      await app.expand('filter');
      await app.tid('filter-input').fill(JSON.stringify({ op: 'type', types: [ty] }));
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      await expect(app.tid('filter-error')).toHaveText('');
      await app.tid('filter-input').fill('{"op":"type","types":[');
      await expect(app.tid('filter-error')).not.toHaveText('');
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(want));
      await app.tid('filter-input').fill('{"op":"all"}');
      await expect(app.tid('filter-error')).toHaveText('');
      await expect(app.tid('node-count')).toHaveAttribute('data-visible', String(s.nodes.length));
    });

    const box = async (app: App, id: string) => (await app.tid(id).boundingBox())!;
    /** Drag the centre of splitter `id` by (dx, dy) with real pointer events. */
    async function dragSplitter(app: App, id: string, dx: number, dy: number) {
      const b = await box(app, `splitter-${id}`);
      const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
      await app.page.mouse.move(x, y);
      await app.page.mouse.down();
      await app.page.mouse.move(x + dx / 2, y + dy / 2, { steps: 4 });
      await app.page.mouse.move(x + dx, y + dy, { steps: 4 });
      await app.page.mouse.up();
    }
    const canvasMatchesCss = async (app: App) =>
      app.tid('canvas').evaluate((c: HTMLCanvasElement) => Math.abs(c.width - c.clientWidth * devicePixelRatio) <= 1 && Math.abs(c.height - c.clientHeight * devicePixelRatio) <= 1);

    test('splitters: side bars and bottom bar resize by drag and keys, persist across reload, double-click resets, canvas follows', async ({ app, page }) => {
      const l0 = (await box(app, 'sidebar-left')).width;
      const r0 = (await box(app, 'sidebar-right')).width;
      const c0 = (await box(app, 'canvas')).width;
      await dragSplitter(app, 'left', 80, 0);
      expect((await box(app, 'sidebar-left')).width).toBeCloseTo(l0 + 80, 0);
      await dragSplitter(app, 'right', -60, 0);
      expect((await box(app, 'sidebar-right')).width).toBeCloseTo(r0 + 60, 0);
      await expect.poll(async () => (await box(app, 'canvas')).width).toBeCloseTo(c0 - 140, 0);
      await expect.poll(() => canvasMatchesCss(app)).toBe(true);
      const h0 = (await box(app, 'bottom-bar')).height;
      await dragSplitter(app, 'bottom', 0, -70);
      expect((await box(app, 'bottom-bar')).height).toBeCloseTo(h0 + 70, 0);
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'mid');
      await expect.poll(() => canvasMatchesCss(app)).toBe(true);
      // clamps
      await dragSplitter(app, 'left', -2000, 0);
      expect((await box(app, 'sidebar-left')).width).toBe(200);
      await dragSplitter(app, 'left', 3000, 0);
      expect((await box(app, 'sidebar-left')).width).toBeLessThanOrEqual(640);
      await dragSplitter(app, 'left', -2000, 0);
      // keyboard
      await app.tid('splitter-left').focus();
      await page.keyboard.press('ArrowRight');
      expect((await box(app, 'sidebar-left')).width).toBeCloseTo(216, 0);
      await page.keyboard.press('Shift+ArrowLeft');
      expect((await box(app, 'sidebar-left')).width).toBe(200);
      // persists
      await dragSplitter(app, 'left', 100, 0);
      const l1 = (await box(app, 'sidebar-left')).width;
      const r1 = (await box(app, 'sidebar-right')).width;
      const h1 = (await box(app, 'bottom-bar')).height;
      await page.reload();
      await app.waitStable();
      expect((await box(app, 'sidebar-left')).width).toBeCloseTo(l1, 0);
      expect((await box(app, 'sidebar-right')).width).toBeCloseTo(r1, 0);
      expect((await box(app, 'bottom-bar')).height).toBeCloseTo(h1, 0);
      // double-click resets that item only
      await app.tid('splitter-left').dblclick();
      expect((await box(app, 'sidebar-left')).width).toBeCloseTo(l0, 0);
      expect((await box(app, 'sidebar-right')).width).toBeCloseTo(r1, 0);
      // collapse / maximise still work with the splitter
      await app.tid('bottom-max').click();
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'max');
      await app.tid('bottom-toggle').click();
      await app.tid('bottom-toggle').click();
      await dragSplitter(app, 'bottom', 0, 20);
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'mid');
    });

    test('Reset layout restores sizes, collapsed sidebars/panels and the bottom bar (also after reload)', async ({ app, page }) => {
      const l0 = (await box(app, 'sidebar-left')).width;
      const h0 = (await box(app, 'bottom-bar')).height;
      await dragSplitter(app, 'left', 90, 0);
      await dragSplitter(app, 'bottom', 0, -60);
      await app.tid('sidebar-toggle-right').click();
      await app.tid('panel-toggle-filter').click();
      await app.tid('panel-toggle-legend').click();
      await app.tid('bottom-max').click();
      await app.tid('layout-reset').click();
      expect((await box(app, 'sidebar-left')).width).toBeCloseTo(l0, 0);
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'mid');
      expect((await box(app, 'bottom-bar')).height).toBeCloseTo(h0, 0);
      await expect(app.tid('sidebar-right')).toHaveAttribute('data-collapsed', 'false');
      await expect(app.tid('panel-filter')).toHaveAttribute('data-open', 'true');
      await expect(app.tid('panel-legend')).toHaveAttribute('data-open', 'true');
      await expect(app.tid('app')).toHaveAttribute('data-mode', mode);
      await page.reload();
      await app.waitStable();
      expect((await box(app, 'sidebar-left')).width).toBeCloseTo(l0, 0);
      await expect(app.tid('panel-filter')).toHaveAttribute('data-open', 'true');
    });

    test('Ask: Ctrl+Enter and Cmd+Enter submit, Enter and Shift+Enter only add lines', async ({ app, mockLlm, page }) => {
      await app.expand('llm');
      mockLlm.reply({ op: 'all' });
      const input = app.tid('llm-input');
      await input.fill('first');
      await input.press('Enter');
      await input.pressSequentially('second');
      await input.press('Shift+Enter');
      await expect(input).toHaveValue('first\nsecond\n');
      expect(mockLlm.requests.length).toBe(0);
      await input.press('Control+Enter');
      await expect(app.tid('llm-status')).toHaveAttribute('data-state', 'done');
      expect(mockLlm.requests.length).toBe(1);
      await expect(input).toHaveValue('first\nsecond\n'); // not modified by the key
      await input.press('Meta+Enter');
      await expect.poll(() => mockLlm.requests.length).toBe(2);
    });

    test('placeholders are never clipped (also at the minimum sidebar width); contrast >= 4.5:1', async ({ app }) => {
      await app.expand('llm');
      await dragSplitter(app, 'left', -400, 0);
      for (const id of ['llm-input', 'filter-input']) {
        const r = await app.tid(id).evaluate((e: HTMLTextAreaElement) => {
          const cs = getComputedStyle(e);
          const m = document.createElement('div');
          m.textContent = e.placeholder;
          m.style.cssText = `position:absolute;visibility:hidden;white-space:pre-wrap;overflow-wrap:anywhere;box-sizing:border-box;width:${e.clientWidth}px;font:${cs.font};padding:${cs.padding}`;
          document.body.appendChild(m);
          const need = m.scrollHeight, have = e.clientHeight;
          m.remove();
          return { need, have };
        });
        expect(r.need, `${id} placeholder height`).toBeLessThanOrEqual(r.have);
      }
      const ratio = await app.tid('filter-input').evaluate((e) => {
        const lum = (c: string) => { const v = c.match(/[\d.]+/g)!.slice(0, 3).map(Number).map((x) => { x /= 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]; };
        const ph = getComputedStyle(e, '::placeholder'), cs = getComputedStyle(e);
        const [a, b] = [lum(ph.color), lum(cs.backgroundColor)].sort((x, y) => y - x);
        return (a + 0.05) / (b + 0.05) / (1 / Math.max(1, +ph.opacity || 1));
      });
      expect(ratio).toBeGreaterThanOrEqual(4.5);
    });

    test('canvas is exactly the free area between the panels; legend is outside the canvas; nothing is cut off', async ({ app, page }) => {
      const check = async () => {
        const cv = (await app.tid('canvas').boundingBox())!;
        const l = (await app.tid('sidebar-left').boundingBox())!, r = (await app.tid('sidebar-right').boundingBox())!;
        const b = (await app.tid('bottom-bar').boundingBox())!;
        expect(Math.abs(cv.x - (l.x + l.width))).toBeLessThan(1.5);
        expect(Math.abs(cv.x + cv.width - r.x)).toBeLessThan(1.5);
        expect(Math.abs(cv.y + cv.height - b.y)).toBeLessThan(1.5);
        const lg = (await app.tid('panel-legend').boundingBox())!;
        expect(lg.x + lg.width <= cv.x + 1 || lg.x >= cv.x + cv.width - 1).toBe(true);
        const s = await app.snap();
        for (const n of s.nodes.filter((n) => n.visible)) {
          expect(n.sx, n.id).toBeGreaterThanOrEqual(cv.x - 1);
          expect(n.sx, n.id).toBeLessThanOrEqual(cv.x + cv.width + 1);
          expect(n.sy, n.id).toBeGreaterThanOrEqual(cv.y - 1);
          expect(n.sy, n.id).toBeLessThanOrEqual(cv.y + cv.height + 1);
        }
      };
      await check();
      await dragSplitter(app, 'left', 120, 0);
      await app.waitStable();
      await expect.poll(async () => { try { await check(); return true; } catch { return false; } }).toBe(true);
      await dragSplitter(app, 'right', 100, 0);
      await app.waitStable();
      await expect.poll(async () => { try { await check(); return true; } catch { return false; } }).toBe(true);
    });

    test('Ask and Filter boxes: fixed to the sidebar width at any sidebar width, not resizable, grow and shrink with content, placeholders', async ({ app }) => {
      await app.expand('llm');
      for (const id of ['llm-input', 'filter-input']) {
        const ta = app.tid(id);
        await expect(ta).toHaveAttribute('placeholder', /.+/);
        expect(await ta.evaluate((e) => getComputedStyle(e).resize)).toBe('none');
      }
      await expect(app.tid('llm-hint')).toHaveText(/(Ctrl|Cmd)\+Enter to run, Ctrl\+J to focus/);
      for (const dx of [0, -90, 150]) {
        if (dx) await dragSplitter(app, 'left', dx, 0);
        for (const id of ['llm-input', 'filter-input']) {
          const w = await app.tid(id).evaluate((e) => {
            const body = e.closest('.panel-body') as HTMLElement;
            const cs = getComputedStyle(body);
            return { ta: e.getBoundingClientRect().width, inner: body.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight), over: body.scrollWidth > body.clientWidth };
          });
          expect(w.ta).toBeCloseTo(w.inner, 0);
          expect(w.over).toBe(false);
        }
        const side = await app.tid('sidebar-left').evaluate((e) => e.querySelector('.side-body')!.scrollWidth <= e.querySelector('.side-body')!.clientWidth);
        expect(side).toBe(true);
      }
      for (const id of ['llm-input', 'filter-input']) {
        const ta = app.tid(id);
        const h = async () => (await ta.boundingBox())!.height;
        const h0 = await h();
        expect(h0).toBeGreaterThan(40);
        expect(h0).toBeLessThan(90);
        await ta.fill('a\nb\nc\nd\ne\nf');
        const h1 = await h();
        expect(h1).toBeGreaterThan(h0 + 30);
        await ta.fill(Array(60).fill('x').join('\n'));
        const h2 = await h();
        expect(h2).toBeLessThan(260);
        expect(await ta.evaluate((e) => e.scrollHeight > e.clientHeight)).toBe(true);
        await ta.fill('');
        expect(await h()).toBeCloseTo(h0, 0);
      }
    });

    // ---- Slice C: history, keymap, glossary, hover, reset, fullscreen, copy ----
    /** Current history state from the DOM. */
    const hist = async (app: App) => ({
      len: Number(await app.tid('history').getAttribute('data-length')),
      idx: Number(await app.tid('history').getAttribute('data-index')),
    });
    /** A visible, clickable node other than the selection. */
    const otherNode = async (app: App) => {
      const s = await app.snap();
      const n = (await app.clickable(s, 60)).find((x) => x.id !== s.selected);
      expect(n, 'another clickable node').toBeTruthy();
      return n!;
    };

    test('history records selections from every source; back/forward (buttons, [ ], Alt+arrows) never push; each mode', async ({ app, page }) => {
      const sel = () => app.tid('selected-node');
      let len = 0;
      /** One selection source just fired: exactly one entry was appended and it is the current one. */
      const pushed = async (id: string) => {
        await expect(sel()).toHaveText(id);
        len++;
        expect(await hist(app)).toEqual({ len, idx: len - 1 });
      };
      await expect(app.tid('history-back')).toBeDisabled();
      await expect(app.tid('history-forward')).toBeDisabled();
      // search
      const start = await app.pick(await app.snap(), 2);
      await select(app, start.id);
      await pushed(start.id);
      await expect(app.tid('history-back')).toBeDisabled();
      // link-item in the details
      const link = app.tid('link-item').and(page.locator(':not([disabled])')).first();
      const viaLink = (await link.getAttribute('data-id'))!;
      await link.click();
      await pushed(viaLink);
      // canvas click
      await app.waitStable();
      const c = await otherNode(app);
      await page.mouse.click(c.sx, c.sy);
      await pushed(c.id);
      // bottom bar
      const item = app.tid('sandwich-item').and(page.locator(':not([disabled])')).first();
      expect(await item.count(), 'a selected node with ancestors or descendants').toBeGreaterThan(0);
      const viaBar = (await item.getAttribute('data-id'))!;
      await item.click();
      await pushed(viaBar);
      // constraints panel (source button): find a node showing one (the default graph has layer constraints)
      const probe = await app.findNodeWith('[data-testid=constraint-source]');
      expect(probe, 'a node with a constraint source').toBeTruthy();
      const h0 = await hist(app);
      len = h0.len;
      expect(h0.idx).toBe(len - 1);
      const src = app.tid('constraint-source').first();
      const target = (await src.textContent())!;
      await src.click();
      if (target !== probe) await pushed(target);
      else expect((await hist(app)).len).toBe(len);
      // back: button, Alt+Left, `[`; never pushes; forward becomes available
      const top = len - 1;
      expect(top).toBeGreaterThanOrEqual(4);
      const atTop = (await sel().textContent())!;
      await app.tid('history-back').click();
      await expect(app.tid('history')).toHaveAttribute('data-index', String(top - 1));
      expect(await sel().textContent()).not.toBe(atTop);
      await expect(app.tid('history-forward')).toBeEnabled();
      const prev = (await sel().textContent())!;
      await page.keyboard.press('Alt+ArrowLeft');
      await expect(app.tid('history')).toHaveAttribute('data-index', String(top - 2));
      await page.keyboard.press('[');
      await expect(app.tid('history')).toHaveAttribute('data-index', String(top - 3));
      expect((await hist(app)).len).toBe(len);
      // forward: `]`, Alt+Right, button return to the top unchanged
      await page.keyboard.press(']');
      await page.keyboard.press('Alt+ArrowRight');
      await app.tid('history-forward').click();
      await expect(app.tid('history')).toHaveAttribute('data-index', String(top));
      expect(await sel().textContent()).toBe(atTop);
      await expect(app.tid('history-forward')).toBeDisabled();
      await app.tid('history-back').click();
      expect(await sel().textContent()).toBe(prev);
      await page.keyboard.press(']');
      expect(await sel().textContent()).toBe(atTop);
      expect(await hist(app)).toEqual({ len, idx: top });
      // Esc clears the selection but not the history; back then returns to the current entry
      await page.keyboard.press('Escape');
      await expect(sel()).toHaveText('');
      expect(await hist(app)).toEqual({ len, idx: top });
      await page.keyboard.press('[');
      await expect(sel()).toHaveText(atTop);
      expect((await hist(app)).idx).toBe(top);
      // a new selection after going back drops the forward entries
      await page.keyboard.press('[');
      await expect(app.tid('history')).toHaveAttribute('data-index', String(top - 1));
      await app.waitStable();
      const n = await otherNode(app);
      await page.mouse.click(n.sx, n.sy);
      await expect(sel()).toHaveText(n.id);
      expect(await hist(app)).toEqual({ len: top + 1, idx: top });
      await expect(app.tid('history-forward')).toBeDisabled();
    });

    test('history skips nodes hidden by a filter; hotkeys are ignored while typing in a text field', async ({ app, page }) => {
      const s = await app.snap();
      const [a, b] = (() => {
        const e = s.edges.find(([x, y]) => s.nodes.find((n) => n.id === x)!.type !== s.nodes.find((n) => n.id === y)!.type && x !== y)!;
        return [e[0], e[1]];
      })();
      await select(app, a);
      await select(app, b);
      expect(await hist(app)).toEqual({ len: 2, idx: 1 });
      // typing `[`, `c`, `g`, `?`, `/`, `r` in a text field must not navigate, toast, open overlays or reset
      await app.expand('filter');
      await app.tid('filter-input').click();
      await page.keyboard.type('[cg?/r');
      await expect(app.tid('selected-node')).toHaveText(b);
      await expect(app.tid('toast')).toBeHidden();
      await expect(app.tid('glossary')).toBeHidden();
      await expect(app.tid('help')).toBeHidden();
      await expect(app.tid('search-modal')).toBeHidden();
      await expect(app.tid('filter-input')).toHaveValue('[cg?/r');
      // hide a (different type than b): back finds nothing to go to
      const bt = s.nodes.find((n) => n.id === b)!.type;
      await app.setFilter(JSON.stringify({ op: 'type', types: [bt] }));
      await app.tid('history-back').focus();
      await page.keyboard.press('[');
      await expect(app.tid('selected-node')).toHaveText(b);
      expect((await hist(app)).idx).toBe(1);
      // reset graph shows it again, and back works
      await page.keyboard.press('r');
      await page.keyboard.press('[');
      await expect(app.tid('selected-node')).toHaveText(a);
      expect(await hist(app)).toEqual({ len: 2, idx: 0 });
    });

    test('reset graph clears filter, search and depth: all nodes shown (button and r key)', async ({ app, page }) => {
      const total = (await app.snap()).nodes.length;
      for (const how of ['button', 'key'] as const) {
        const ty = (await app.snap()).nodes[0].type;
        await app.setFilter(JSON.stringify({ op: 'type', types: [ty] }));
        await expect.poll(async () => (await app.snap()).visibleCount).toBeLessThan(total);
        await page.keyboard.press('Control+k');
        await app.tid('search-input').fill((await app.snap()).nodes[0].id.slice(0, 3));
        await app.tid('search-filter-toggle').check();
        await page.keyboard.press('Escape');
        await expect(app.tid('search-chip')).toBeVisible();
        if (mode !== 'hierarchical') {
          const s = await app.snap();
          const vis = s.nodes.filter((n) => n.visible);
          await select(app, vis[0].id);
          await app.tid('depth-slider').fill('1');
          await expect(app.tid('depth-value')).toHaveAttribute('data-depth', '1');
        }
        if (how === 'button') await app.tid('reset-graph').click();
        else { await page.locator('body').click({ position: { x: 1, y: 1 } }); await page.keyboard.press('r'); }
        await expect(app.tid('filter-input')).toHaveValue('');
        await expect(app.tid('search-chip')).toBeHidden();
        await expect(app.tid('search-filter-toggle')).not.toBeChecked();
        if (mode === 'inspector') {
          await expect(app.tid('depth-value')).toHaveAttribute('data-depth', '0');
          await expect.poll(async () => (await app.snap()).visibleCount).toBe(total);
        } else {
          // fixed modes show the selection's neighbourhood; with no selection it is every node
          await page.keyboard.press('Escape');
          await expect.poll(async () => (await app.snap()).visibleCount).toBe(total);
        }
        await page.keyboard.press('Escape');
      }
    });

    test('? overlay lists the single keymap table; g opens the glossary; Esc closes; tooltips and hint use the same labels', async ({ app, page }) => {
      await expect(app.tid('help')).toBeHidden();
      await page.keyboard.press('?');
      await expect(app.tid('help')).toBeVisible();
      const rows = app.tid('help-row');
      const actions = await rows.evaluateAll((els) => els.map((e) => e.getAttribute('data-action')));
      for (const a of ['mode-inspector', 'mode-radial', 'mode-hierarchical', 'back', 'forward', 'search', 'ask', 'copy-id', 'help', 'glossary', 'fullscreen', 'reset-graph', 'escape']) expect(actions).toContain(a);
      expect(new Set(actions).size).toBe(actions.length);
      const keysOf = async (a: string) => (await app.tid('help').locator(`[data-action="${a}"]`).getAttribute('data-keys'))!;
      expect(await keysOf('back')).toContain('Alt+Left');
      expect(await keysOf('glossary')).toBe('g');
      // header tooltips come from the same table
      expect(await app.tid('history-back').getAttribute('title')).toContain(await keysOf('back'));
      expect(await app.tid('help-open').getAttribute('title')).toContain(await keysOf('help'));
      expect(await app.tid('reset-graph').getAttribute('title')).toContain(await keysOf('reset-graph'));
      expect(await app.tid(`mode-${mode}`).getAttribute('title')).toContain('key ');
      await page.keyboard.press('Escape');
      await expect(app.tid('help')).toBeHidden();
      await app.tid('help-open').click();
      await expect(app.tid('help')).toBeVisible();
      await app.tid('help-close').click();
      await expect(app.tid('help')).toBeHidden();
      // glossary: key and button; its hint quotes the table's keys
      await page.keyboard.press('g');
      await expect(app.tid('glossary')).toBeVisible();
      await expect(app.tid('glossary-hint')).toContainText(await keysOf('help'));
      await expect(app.tid('glossary-hint')).toContainText(await keysOf('glossary'));
      await page.keyboard.press('Escape');
      await expect(app.tid('glossary')).toBeHidden();
      await app.tid('glossary-open').click();
      await expect(app.tid('glossary')).toBeVisible();
      await expect(app.tid('glossary-howto')).toBeVisible();
      // every node/edge type of the graph is listed with an example; specgraph's own types are always listed
      const s = await app.snap();
      const present = new Set(s.nodes.map((n) => n.type));
      const nodeTypes = await app.tid('glossary-node-type').evaluateAll((els) => els.map((e) => [e.getAttribute('data-type'), e.getAttribute('data-present')]));
      for (const t of present) expect(nodeTypes).toContainEqual([t, 'true']);
      for (const t of ['feature', 'layer', 'behavior', 'decision', 'policy']) expect(nodeTypes.map((x) => x[0])).toContain(t);
      const edgeTypes = await app.tid('glossary-edge-type').evaluateAll((els) => els.map((e) => [e.getAttribute('data-type'), e.getAttribute('data-present')]));
      for (const t of new Set(s.edges.map((e) => e[2]))) expect(edgeTypes).toContainEqual([t, 'true']);
      for (const t of ['contains', 'depends_on', 'constrains', 'implements', 'derived_from', 'verified_by', 'supersedes']) expect(edgeTypes.map((x) => x[0])).toContain(t);
      // implements / verified_by text lists exactly ursus' allowed pairs (docs/edge-types.md)
      const allowed: Record<string, string[]> = {
        implements: ['behavior -> domain', 'api_contract -> domain', 'behavior -> api_contract', 'behavior -> ui_contract'],
        verified_by: ['behavior -> pipeline', 'behavior -> equivalence_contract', 'equivalence_contract -> pipeline', 'behavior -> policy', 'policy -> decision'],
      };
      for (const [t, pairs] of Object.entries(allowed)) {
        const text = (await app.tid('glossary-edge-type').and(app.page.locator(`[data-type=${t}]`)).textContent())!;
        expect(text.match(/Allowed: (.*?)\./)![1].split(', ')).toEqual(pairs);
      }
      // text is ursus' vocab description + usage note (vocab.rs), rendered not hand-written
      const textOf = async (kind: string, t: string) => (await app.tid(`glossary-${kind}-type`).and(app.page.locator(`[data-type=${t}]`)).textContent())!;
      expect(await textOf('node', 'feature')).toContain('A user-visible capability; groups behaviors. Use it to group behaviors; link children with `contains`.');
      expect(await textOf('edge', 'implements')).toContain('A behavior or contract realises the domain or API contract it names.');
      await app.tid('glossary-close').click();
      await expect(app.tid('glossary')).toBeHidden();
      // the keymap actually drives behaviour (mode keys come from the same table)
      await page.keyboard.press(mode === 'inspector' ? '2' : '1');
      await expect(app.tid('app')).not.toHaveAttribute('data-mode', mode);
    });

    test('glossary node glyphs, diagrams and how-to mockups match the legend and canvas, light and dark, with AA contrast', async ({ app, page }) => {
      const s = await app.snap();
      const shapeOf = new Map(s.nodes.map((n) => [n.type, n.shape]));
      for (let round = 0; round < 2; round++) {
        await page.keyboard.press('g');
        await expect(app.tid('glossary')).toBeVisible();
        const gl = await app.tid('glossary-node-type').evaluateAll((els) =>
          els.map((e) => { const g = e.querySelector('[data-testid=glossary-glyph]')!; return [e.getAttribute('data-type'), e.getAttribute('data-present'), g.getAttribute('data-shape'), g.getAttribute('data-color'), g.querySelector('svg')!.getAttribute('data-shape'), g.querySelector('.glyph-shape')!.getAttribute('fill')]; }));
        const lg = await app.tid('legend-item').evaluateAll((els) => els.map((e) => [e.getAttribute('data-type'), e.getAttribute('data-shape'), e.getAttribute('data-color')]));
        expect(lg.length).toBeGreaterThan(0);
        for (const [t, shape, color] of lg) {
          const row = gl.find((r) => r[0] === t)!;
          expect(row[1]).toBe('true');
          expect([row[2], row[3], row[4], row[5]]).toEqual([shape, color, shape, color]);
          expect(shapeOf.get(t!)).toBe(shape);
        }
        // absent types still get a glyph, distinct (colour, shape) from every other
        const pairs = gl.map((r) => `${r[2]}|${r[3]}`);
        expect(new Set(pairs).size).toBe(pairs.length);
        // every node and edge entry has a visual example; diagram glyphs of present types equal the legend's
        const entries = await app.tid('glossary-example').evaluateAll((els) => els.filter((e) => e.getAttribute('data-kind') !== 'mock').map((e) => [e.getAttribute('data-kind'), e.getAttribute('data-type'), e.querySelectorAll('[data-testid=glossary-diagram-node]').length, e.querySelector('svg')!.getBoundingClientRect().width]));
        const listed = await app.tid('glossary-node-type').count() + await app.tid('glossary-edge-type').count();
        expect(entries.length).toBe(listed);
        for (const e of entries) { expect(e[2]).toBeGreaterThan(0); expect(e[3]).toBeGreaterThan(0); }
        const dn = await app.tid('glossary-diagram-node').evaluateAll((els) => els.map((e) => [e.getAttribute('data-type'), e.getAttribute('data-shape'), e.getAttribute('data-color'), e.querySelector('.glyph-shape')!.getAttribute('fill')]));
        for (const [t, shape, color] of lg) {
          const mine = dn.filter((d) => d[0] === t);
          expect(mine.length).toBeGreaterThan(0);
          for (const d of mine) expect(d).toEqual([t, shape, color, color]);
        }
        // how-to mockups: all present, callouts unique, nothing duplicates a real test id
        const mocks = await app.tid('glossary-howto').locator('figure.mock').evaluateAll((els) => els.map((e) => e.getAttribute('data-testid')));
        expect(mocks).toEqual(['select', 'modes', 'search', 'depth', 'history', 'fullscreen', 'keymap'].map((x) => `glossary-mock-${x}`));
        const ids = await page.locator('[data-testid^=glossary-mock-]').evaluateAll((els) => els.map((e) => e.getAttribute('data-testid')));
        expect(new Set(ids).size).toBe(ids.length);
        for (const id of ['mode-toggle', 'history', 'search-button', 'canvas', 'legend', 'bottom-bar', 'sidebar-left', 'fullscreen-toggle', 'help-open']) await expect(app.tid(id)).toHaveCount(1);
        // AA contrast of callouts, captions and mockup text against their backgrounds
        const ratios = await page.evaluate(() => {
          const lum = (c: string) => { const m = c.match(/[\d.]+/g)!.map(Number); const f = (v: number) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(m[0]) + 0.7152 * f(m[1]) + 0.0722 * f(m[2]); };
          const bgOf = (el: Element): string => { for (let e: Element | null = el; e; e = e.parentElement) { const b = getComputedStyle(e).backgroundColor; if (!b.startsWith('rgba(0, 0, 0, 0')) return b; } return 'rgb(255,255,255)'; };
          const r = (el: Element) => { const a = lum(getComputedStyle(el).color), b = lum(bgOf(el)); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); };
          const sel = ['.mock-n', '.mock figcaption', '.mock-panel', '.mock-bottom', '.mock-head strong', '.mock .seg button.on'];
          return sel.map((q) => [q, Math.min(...[...document.querySelectorAll(q)].map(r))]);
        });
        for (const [q, v] of ratios) expect(v, String(q)).toBeGreaterThanOrEqual(4.5);
        await page.keyboard.press('Escape');
        await expect(app.tid('glossary')).toBeHidden();
        await app.tid('theme-toggle').click();
      }
    });

    test('hover shows a details card in every mode without breaking select, drag or pan', async ({ app, page }) => {
      const s0 = await app.snap();
      const n0 = await app.pick(s0, 2);
      await select(app, n0.id); // fixed modes need a selection to have neighbours; inspector is fine too
      await app.waitStable();
      const s = await app.snap();
      const n = await otherNode(app);
      await expect(app.tid('hover-card')).toHaveCount(0);
      await page.mouse.move(n.sx - 80, n.sy - 80);
      await page.mouse.move(n.sx, n.sy, { steps: 4 });
      await expect(app.tid('hover-card')).toBeVisible();
      await expect(app.tid('hover-card')).toHaveAttribute('data-id', n.id);
      await expect(app.tid('hover-title')).not.toHaveText('');
      await expect(app.tid('hover-type')).toContainText(n.type);
      // the card does not take pointer events: pressing still hits the node underneath
      await page.mouse.down();
      await expect(app.tid('hover-card')).toHaveCount(0);
      await expect(app.tid('selected-node')).toHaveText(n.id);
      // a fixed layout re-centres on the pressed node (synchronously)
      const pressed = (await app.snap()).nodes.find((x) => x.id === n.id)!;
      await page.mouse.move(n.sx + 40, n.sy + 25, { steps: 5 });
      await page.mouse.up();
      await app.waitStable();
      const after = await app.snap();
      const moved = after.nodes.find((x) => x.id === n.id)!;
      if (mode === 'inspector') expect(Math.hypot(moved.x - pressed.x, moved.y - pressed.y), 'dragged').toBeGreaterThan(1);
      else { expect(moved.x).toBeCloseTo(pressed.x, 6); expect(moved.y).toBeCloseTo(pressed.y, 6); } // fixed layouts pan instead
      // the card is gone after pointer leaves the canvas; pan on the background keeps working with hover available
      const box = (await app.tid('canvas').boundingBox())!;
      await page.mouse.move(box.x - 20, box.y + 100);
      await expect(app.tid('hover-card')).toHaveCount(0);
      const p0 = await app.snap();
      const sel = p0.nodes.find((x) => x.id === n.id)!;
      await page.mouse.move(sel.sx, sel.sy);
      await expect(app.tid('hover-card')).toBeVisible();
      await page.mouse.wheel(0, -100);
      await expect.poll(async () => (await app.snap()).k).toBeGreaterThan(p0.k);
    });

    test('hover card stays adjacent to its node through zoom, pan and mode change, or hides', async ({ app, page }) => {
      const n = await otherNode(app);
      await page.mouse.move(n.sx - 60, n.sy - 60);
      await page.mouse.move(n.sx, n.sy, { steps: 4 });
      await expect(app.tid('hover-card')).toBeVisible();
      const adjacent = async () => {
        const id = await app.tid('hover-card').getAttribute('data-id');
        const node = (await app.snap()).nodes.find((x) => x.id === id)!;
        const b = (await app.tid('hover-card').boundingBox())!;
        // the card (placed right/below, or clamped inside the canvas) lies within a few px of the node centre
        const dx = Math.max(b.x - node.sx, 0, node.sx - (b.x + b.width));
        const dy = Math.max(b.y - node.sy, 0, node.sy - (b.y + b.height));
        expect(Math.hypot(dx, dy)).toBeLessThan(node.r * 2 + 30);
      };
      await adjacent();
      // zoom with the wheel away from the node: it moves, the card must follow (or hide if no longer hovered)
      await page.mouse.wheel(0, -300);
      await app.waitStable();
      if (await app.tid('hover-card').count()) await expect(async () => { await adjacent(); }).toPass();
      // mode switch: node moves (or is hidden), the card never stays at the old place
      await page.keyboard.press(mode === 'inspector' ? '2' : '1');
      await app.waitStable();
      if (await app.tid('hover-card').count()) await expect(async () => { await adjacent(); }).toPass();
    });

    test('c copies the selected node id and toasts; f toggles fullscreen and restores only what was open', async ({ app, page, context }) => {
      await context.grantPermissions(['clipboard-read', 'clipboard-write']);
      await page.keyboard.press('c');
      await expect(app.tid('toast')).toBeVisible(); // nothing selected: tells so
      const n = await app.pick(await app.snap(), 1);
      await select(app, n.id);
      await page.locator('body').click({ position: { x: 1, y: 1 } });
      await page.keyboard.press('c');
      await expect(app.tid('toast')).toContainText(n.id);
      expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(n.id);
      await expect(app.tid('toast')).toBeHidden({ timeout: 6000 });
      // fullscreen: close the right sidebar first; it must stay closed after the round trip
      await app.tid('sidebar-toggle-right').click();
      await expect(app.tid('sidebar-right')).toHaveAttribute('data-collapsed', 'true');
      await page.keyboard.press('f');
      await expect(app.tid('app')).toHaveAttribute('data-fullscreen', 'true');
      await expect(app.tid('sidebar-left')).toHaveAttribute('data-collapsed', 'true');
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'min');
      await app.waitStable();
      await page.keyboard.press('f');
      await expect(app.tid('app')).toHaveAttribute('data-fullscreen', 'false');
      await expect(app.tid('sidebar-left')).toHaveAttribute('data-collapsed', 'false');
      await expect(app.tid('sidebar-right')).toHaveAttribute('data-collapsed', 'true');
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'mid');
      // the header button does the same; a bottom bar that was minimised stays minimised
      await app.tid('bottom-toggle').click();
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'min');
      await app.tid('fullscreen-toggle').click();
      await expect(app.tid('sidebar-left')).toHaveAttribute('data-collapsed', 'true');
      await app.tid('fullscreen-toggle').click();
      await expect(app.tid('sidebar-left')).toHaveAttribute('data-collapsed', 'false');
      await expect(app.tid('bottom-bar')).toHaveAttribute('data-state', 'min');
    });
  });
}

// Mode-specific behaviour (the shared suite above runs in both).
test.describe('modes', () => {
  test('mode switch: segmented control and keys 1/2 (ignored while typing or with modifiers); mode persists', async ({ app, page }) => {
    await app.open(undefined, 'inspector');
    await expect(app.tid('mode-inspector')).toHaveAttribute('aria-pressed', 'true');
    await expect(app.tid('mode-inspector')).toContainText('1');
    await expect(app.tid('mode-radial')).toContainText('2');
    await expect(app.tid('mode-hierarchical')).toContainText('3');
    await page.keyboard.press('3');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'hierarchical');
    await expect(app.tid('mode-hierarchical')).toHaveAttribute('aria-pressed', 'true');
    await page.keyboard.press('2');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'radial');
    await expect(app.tid('mode-radial')).toHaveAttribute('aria-pressed', 'true');
    await page.reload();
    await app.waitStable();
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'radial');
    await app.tid('mode-inspector').click();
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
    await app.tid('mode-radial').click();
    await expect(app.tid('mode-toggle')).toHaveAttribute('data-mode', 'radial');
    await page.keyboard.press('1');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
    // ignored while typing (filter box, search box) and with modifiers
    await app.tid('filter-input').fill('2');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
    await page.keyboard.press('Control+k');
    await app.tid('search-input').press('2');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
    await expect(app.tid('search-input')).toHaveValue('2');
    await page.keyboard.press('Escape');
    await page.locator('body').click({ position: { x: 5, y: 5 } });
    await page.keyboard.press('Control+2');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
  });

  test('Ctrl+J focuses the Ask input from any focus state (search open, text field, collapsed panel/sidebar); Cmd+J untouched', async ({ app, page }) => {
    await app.open(undefined, 'inspector');
    await expect(app.tid('panel-llm')).toHaveAttribute('data-open', 'false');
    await page.keyboard.press('Control+j');
    await expect(app.tid('panel-llm')).toHaveAttribute('data-open', 'true');
    await expect(app.tid('llm-input')).toBeFocused();
    await app.tid('filter-input').focus();
    await page.keyboard.press('Control+j');
    await expect(app.tid('llm-input')).toBeFocused();
    await page.keyboard.press('Control+k');
    await expect(app.tid('search-input')).toBeFocused();
    await page.keyboard.press('Control+j');
    await expect(app.tid('llm-input')).toBeFocused();
    await expect(app.tid('search-modal')).toBeHidden();
    await app.tid('sidebar-toggle-left').click();
    await app.tid('canvas').click({ position: { x: 5, y: 5 } });
    await page.keyboard.press('Control+j');
    await expect(app.tid('sidebar-left')).toHaveAttribute('data-collapsed', 'false');
    await expect(app.tid('llm-input')).toBeFocused();
    await page.keyboard.press('2'); // typing in the Ask box is not a hotkey
    await expect(app.tid('llm-input')).toHaveValue('2');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
  });

  test('hotkeys 1/2 work whatever non-text control has focus (slider, button, checkbox, canvas, after search Esc)', async ({ app, page }) => {
    await app.open(undefined, 'inspector');
    const mode = () => app.tid('app').getAttribute('data-mode');
    const flip = async (label: string, how: 'press' | 'dispatch') => {
      for (const [k, want] of [['2', 'radial'], ['1', 'inspector']] as const) {
        if (how === 'press') await page.keyboard.press(k);
        else await page.evaluate((key) => {
          const t = document.activeElement ?? document.body;
          t.dispatchEvent(new KeyboardEvent('keydown', { key, code: 'Digit' + key, bubbles: true, cancelable: true }));
        }, k);
        await expect(app.tid('app'), `${label} via ${how}: key ${k}`).toHaveAttribute('data-mode', want);
      }
    };
    const focusSteps: [string, () => Promise<void>][] = [
      ['canvas click', async () => { const s = await app.snap(); const n = await app.pick(s, 3); await page.mouse.click(n.sx, n.sy); }],
      ['depth slider', async () => { await app.expand('view'); await app.tid('depth-slider').focus(); await app.tid('depth-slider').press('ArrowRight'); }],
      ['bundle button', async () => { await app.tid('bundle-toggle').click(); await app.tid('bundle-toggle').click(); }],
      ['mode button', async () => { await app.tid('mode-radial').click(); await app.tid('mode-inspector').click(); }],
      ['search checkbox then Esc', async () => {
        await page.keyboard.press('Control+k');
        await app.tid('search-filter-toggle').focus();
        await page.keyboard.press('Escape');
      }],
      ['search input then Esc', async () => {
        await page.keyboard.press('Control+k');
        await expect(app.tid('search-input')).toBeFocused();
        await page.keyboard.press('Escape');
      }],
      ['search input then Ctrl+K toggle', async () => {
        await page.keyboard.press('Control+k');
        await page.keyboard.press('Control+k');
      }],
    ];
    for (const [label, step] of focusSteps) {
      await step();
      await flip(label, 'press');
      await step();
      await flip(label, 'dispatch');
    }
    // numpad keys and Escape/Ctrl+K from a focused slider / button
    await app.tid('depth-slider').focus();
    await page.keyboard.press('Numpad2');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'radial');
    await page.keyboard.press('Numpad1');
    await expect(app.tid('app')).toHaveAttribute('data-mode', 'inspector');
    await page.keyboard.press('Control+k');
    await expect(app.tid('search-modal')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(app.tid('search-modal')).toBeHidden();
    await app.tid('depth-slider').focus();
    await page.keyboard.press('Control+k');
    await expect(app.tid('search-modal')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(app.tid('search-modal')).toBeHidden();
    void mode;
  });

  test('radial: layouts are deterministic (A -> B -> A -> B identical), nodes exactly on their rings', async ({ app }) => {
    await app.open(undefined, 'radial');
    const s = await app.snap();
    const a = await app.pick(s, 3);
    const b = s.nodes.find((n) => n.id === app.neighbours(s, a.id)[0])!;
    const layout = async () => (await app.snap()).nodes.filter((n) => n.visible).map((n) => [n.id, n.x, n.y] as const);
    const visit = async (id: string) => { await select(app, id); await expectModeLayout(app, 'radial'); return layout(); };
    const la = await visit(a.id), lb = await visit(b.id);
    for (let i = 0; i < 2; i++) {
      for (const [id, want] of [[a.id, la], [b.id, lb]] as const) {
        const got = await visit(id);
        expect(got.map((n) => n[0])).toEqual(want.map((n) => n[0]));
        got.forEach((n, j) => { expect(n[1]).toBeCloseTo(want[j][1], 6); expect(n[2]).toBeCloseTo(want[j][2], 6); });
      }
    }
  });

  test('radial: nodes cannot be dragged (pan still works), params panel shows only non-physics params; inspector keeps all', async ({ app, page }) => {
    await app.open(undefined, 'inspector');
    await expect(app.tid('panel-params')).toHaveCount(1);
    await app.setMode('radial');
    await expect(app.tid('panel-params')).toHaveCount(1);
    const n = await app.pick(await app.snap(), 3);
    await select(app, n.id);
    await app.waitStable();
    const before = await app.snap();
    // press the focused (centre) node and drag: in the inspector this moves the node, here it pans
    const c = before.nodes.find((x) => x.id === n.id)!;
    await page.mouse.move(c.sx, c.sy);
    await page.mouse.down();
    await page.mouse.move(c.sx + 60, c.sy + 40, { steps: 6 });
    await page.mouse.up();
    await app.waitStable();
    const after = await app.snap();
    expect(after.selected).toBe(n.id);
    for (const m of before.nodes) {
      const q = after.nodes.find((x) => x.id === m.id)!;
      expect(q.x).toBeCloseTo(m.x, 6);
      expect(q.y).toBeCloseTo(m.y, 6);
    }
    await expectModeLayout(app, 'radial');
    expect(after.nodes.find((x) => x.id === n.id)!.sx).toBeCloseTo(c.sx + 60, 0);
    // pressing and dragging another node selects it, then pans: the new layout is the plain one of that selection
    const t = (await app.clickable(after, 90)).find((x) => x.id !== n.id)!;
    await page.mouse.move(t.sx, t.sy);
    await page.mouse.down();
    await page.waitForTimeout(300); // a held press must not run the force simulation either
    await page.mouse.move(t.sx - 30, t.sy + 20, { steps: 4 });
    await page.waitForTimeout(300);
    await page.mouse.up();
    await expect(app.tid('selected-node')).toHaveText(t.id);
    await expectModeLayout(app, 'radial');
    await app.setMode('inspector');
    await expect(app.tid('panel-params')).toHaveCount(1);
  });

  test('arrowheads are visible, scale with param-arrow_size and vanish at 0', async ({ app, page }) => {
    await app.open(undefined, 'inspector');
    await app.tid('bundle-toggle').click(); // straight edges: the arrow axis is the line between the nodes
    await app.expand('params');
    const s = await app.snap();
    const box = (await app.tid('canvas').boundingBox())!;
    // an edge whose target is well inside the canvas, away from other nodes (so only this edge draws there)
    const inView = (await app.clickable(s, 120)).filter((n) => n.sx > box.x + 120);
    const cand = s.edges.map(([a, b]) => [inView.find((n) => n.id === a), inView.find((n) => n.id === b)] as const)
      .filter(([a, b]) => a && b && a.id !== b.id && Math.hypot(a.sx - b.sx, a.sy - b.sy) > 90);
    expect(cand.length).toBeGreaterThan(0);
    const dpr = await page.evaluate(() => window.devicePixelRatio);
    const probe = async (a: any, b: any, d: number) => {
      // alpha of the canvas at distance d (css px) behind the target boundary, 3 px off the edge line on each side
      return page.evaluate(([ax, ay, bx, by, rb, d, bx0, by0, dpr]) => {
        const c = document.querySelector('[data-testid=canvas]') as HTMLCanvasElement;
        const ctx = c.getContext('2d')!;
        const ang = Math.atan2(by - ay, bx - ax);
        const tx = bx - rb * Math.cos(ang) - d * Math.cos(ang), ty = by - rb * Math.sin(ang) - d * Math.sin(ang);
        return [-1, 1].map((sgn) => {
          const px = tx - sgn * 3 * Math.sin(ang), py = ty + sgn * 3 * Math.cos(ang);
          return ctx.getImageData(Math.round((px - bx0) * dpr), Math.round((py - by0) * dpr), 1, 1).data[3];
        });
      }, [a.sx, a.sy, b.sx, b.sy, b.r * s.k, d, box.x, box.y, dpr] as const);
    };
    // find an edge where the default arrowhead covers both probe points (not hidden by anything else)
    let found: [any, any] | null = null;
    for (const [a, b] of cand) {
      if ((await probe(a, b, 9)).every((v) => v > 0)) { found = [a, b]; break; }
    }
    expect(found, 'an arrowhead of the default size 10 is painted 9 px behind the node boundary').toBeTruthy();
    const [a, b] = found!;
    // shrink: the old size (7) no longer reaches 9 px; at 0 there is no head at all
    const setSize = (v: number) => app.tid('param-arrow_size').evaluate((el: HTMLInputElement, x) => { el.value = String(x); el.dispatchEvent(new Event('input', { bubbles: true })); }, v);
    await setSize(5);
    await expect.poll(async () => (await probe(a, b, 9)).some((v) => v > 0)).toBe(false);
    await setSize(0);
    await expect.poll(async () => (await probe(a, b, 9)).some((v) => v > 0)).toBe(false);
    await setSize(30);
    await expect.poll(async () => (await probe(a, b, 25)).every((v) => v > 0)).toBe(true);
  });

  test('arrowheads are painted on an edge into a small node surrounded by others (specgraph SEARCH-01 -> DEC-NUCLEO)', async ({ app, page }) => {
    await app.open(undefined, 'inspector', OWN_SPECGRAPH);
    await app.tid('bundle-toggle').click(); // straight edges: the arrow axis is the line between the nodes
    await app.expand('params');
    const s = await app.snap();
    const a = s.nodes.find((n) => n.id === 'SEARCH-01')!, b = s.nodes.find((n) => n.id === 'DEC-NUCLEO')!;
    expect(a && b && s.edges.some(([f, t]) => f === 'SEARCH-01' && t === 'DEC-NUCLEO'), 'the edge exists in specgraph/').toBeTruthy();
    const crowd = s.nodes.filter((n) => n.id !== b.id && Math.hypot(n.sx - b.sx, n.sy - b.sy) < 80).length;
    expect(crowd, 'the target has other nodes around it').toBeGreaterThanOrEqual(2);
    // zoom in on the target so the head is large enough for a pixel diff, then compare the canvas around the boundary
    // point of the edge with the head (default size) and without (size 0): only the arrowhead may differ there.
    await page.mouse.move(b.sx, b.sy);
    for (let i = 0; i < 6; i++) await page.mouse.wheel(0, -120);
    await app.waitStable();
    const z = await app.snap();
    const [za, zb] = [z.nodes.find((n) => n.id === 'SEARCH-01')!, z.nodes.find((n) => n.id === 'DEC-NUCLEO')!];
    const box = (await app.tid('canvas').boundingBox())!;
    const dpr = await page.evaluate(() => window.devicePixelRatio);
    const grab = () => page.evaluate(([ax, ay, bx, by, rb, bx0, by0, dpr]) => {
      const ang = Math.atan2(by - ay, bx - ax);
      const cx = bx - (rb + 8) * Math.cos(ang), cy = by - (rb + 8) * Math.sin(ang); // ~ the middle of a size-10 head
      const c = document.querySelector('[data-testid=canvas]') as HTMLCanvasElement;
      const w = 12;
      return Array.from(c.getContext('2d')!.getImageData(Math.round((cx - w / 2 - bx0) * dpr), Math.round((cy - w / 2 - by0) * dpr), Math.round(w * dpr), Math.round(w * dpr)).data);
    }, [za.sx, za.sy, zb.sx, zb.sy, zb.r * z.k, box.x, box.y, dpr] as const);
    const setSize = (v: number) => app.tid('param-arrow_size').evaluate((el: HTMLInputElement, x) => { el.value = String(x); el.dispatchEvent(new Event('input', { bubbles: true })); }, v);
    const withHead = await grab();
    await setSize(0);
    await expect.poll(async () => (await grab()).join() !== withHead.join()).toBe(true);
    const without = await grab();
    let differing = 0;
    for (let i = 3; i < withHead.length; i += 4) if (withHead[i] !== without[i]) differing++;
    expect(differing, 'pixels painted by the arrowhead near the small target node').toBeGreaterThan(10);
  });

  test('hierarchical: selection on the middle row, ancestors above, descendants below; up/down/siblings controls; fixed and deterministic', async ({ app, page }) => {
    await app.open(undefined, 'inspector');
    const before = await app.snap();
    await app.setMode('hierarchical');
    await expect(app.tid('hier-hint')).toBeVisible();
    await expect(app.tid('radial-hint')).toHaveCount(0);
    await expect(app.tid('depth-slider')).toHaveCount(0);
    for (const t of ['hier-up', 'hier-down', 'hier-siblings']) await expect(app.tid(t)).toBeVisible();
    const id = before.nodes.map((n) => n.id).find((x) => closure(before.edges, x, HIER_TYPES, false).size > 1 && closure(before.edges, x, HIER_TYPES, true).size > 1)!;
    const set = (tid: string, v: number) => app.tid(tid).evaluate((el: HTMLInputElement, x) => { el.value = String(x); el.dispatchEvent(new Event('input', { bubbles: true })); }, v);
    await select(app, id);
    await expectModeLayout(app, 'hierarchical');
    const full = (await app.snap()).visibleCount;
    await set('hier-up', 1);
    await set('hier-down', 1);
    await expectModeLayout(app, 'hierarchical');
    const one = await app.snap();
    expect(one.visibleCount).toBeLessThanOrEqual(full);
    expect(one.rowYs.length).toBeLessThanOrEqual(3);
    await app.tid('hier-siblings').check();
    await expectModeLayout(app, 'hierarchical');
    expect((await app.snap()).visibleCount).toBeGreaterThanOrEqual(one.visibleCount);
    await app.tid('hier-siblings').uncheck();
    // 0 = no rows in that direction (siblings still join the selected row), 11 = all (no limit)
    for (const [u, d] of [[0, 3], [3, 0], [0, 0]] as const) {
      await set('hier-up', u);
      await set('hier-down', d);
      await expectModeLayout(app, 'hierarchical');
      const z = await app.snap();
      const ys = z.nodes.filter((n) => n.visible).map((n) => Math.sign(n.y));
      if (u === 0) expect(ys.every((y) => y >= 0)).toBe(true);
      if (d === 0) expect(ys.every((y) => y <= 0)).toBe(true);
      await app.tid('hier-siblings').check();
      await expectModeLayout(app, 'hierarchical');
      await app.tid('hier-siblings').uncheck();
    }
    await expect(app.tid('hier-up')).toHaveValue('0');
    await set('hier-up', 11);
    await set('hier-down', 11);
    await expect(app.tid('hier-up')).toHaveAttribute('data-unlimited', 'true');
    await expectModeLayout(app, 'hierarchical');
    const allRows = await app.snap();
    expect(allRows.rowYs.length).toBe(1 + layers(allRows.edges, id, HIER_TYPES, false) + layers(allRows.edges, id, HIER_TYPES, true));
    await set('hier-up', 3);
    await set('hier-down', 3);
    await expectModeLayout(app, 'hierarchical');
    // deterministic: A -> B -> A gives the identical layout
    const layout = async () => (await app.snap()).nodes.filter((n) => n.visible).map((n) => [n.id, n.x, n.y] as const);
    const la = await layout();
    const nb = app.neighbours(before, id)[0];
    await select(app, nb);
    await expectModeLayout(app, 'hierarchical');
    await select(app, id);
    await expectModeLayout(app, 'hierarchical');
    const again = await layout();
    expect(again.map((n) => n[0])).toEqual(la.map((n) => n[0]));
    again.forEach((n, j) => { expect(n[1]).toBeCloseTo(la[j][1], 6); expect(n[2]).toBeCloseTo(la[j][2], 6); });
    // fixed: dragging a node pans instead; zoom works
    const snap = await app.snap();
    const c = snap.nodes.find((n) => n.id === id)!;
    await page.mouse.move(c.sx, c.sy);
    await page.mouse.down();
    await page.mouse.move(c.sx + 50, c.sy + 30, { steps: 5 });
    await page.mouse.up();
    await app.waitStable();
    const moved = await app.snap();
    snap.nodes.forEach((n, i) => { expect(moved.nodes[i].x).toBeCloseTo(n.x, 6); expect(moved.nodes[i].y).toBeCloseTo(n.y, 6); });
    expect(moved.nodes.find((n) => n.id === id)!.sx).toBeCloseTo(c.sx + 50, 0);
    await page.mouse.move(c.sx + 50, c.sy + 30);
    await page.mouse.wheel(0, -200);
    await expect.poll(async () => (await app.snap()).k).toBeGreaterThan(moved.k);
    // leaving restores the force layout
    await app.setMode('inspector');
    await expectModeLayout(app, 'inspector');
    await expect(app.tid('panel-params')).toHaveCount(1);
    await expect(app.tid('hier-up')).toHaveCount(0);
    const back = await app.snap();
    expect(back.selected).toBe(id);
    expect(back.overlaps).toBe(0);
    expect(back.visibleCount).toBe(before.visibleCount);
  });

  test('radial: selected node in the centre on rings; leaving restores the force layout', async ({ app }) => {
    await app.open(undefined, 'radial');
    await expect(app.tid('radial-hint')).toBeVisible();
    const s = await app.snap();
    const n = await app.pick(s, 3);
    await select(app, n.id);
    await app.waitStable();
    const r = await app.snap();
    expect(r.centre).toBe(n.id);
    expect(r.rings).toBeGreaterThan(0);
    expect(r.overlaps).toBe(0);
    const c = r.nodes.find((x) => x.id === n.id)!;
    expect(Math.hypot(c.x, c.y)).toBeLessThan(1);
    await app.tid('mode-inspector').click();
    await app.waitStable();
    const back = await app.snap();
    expect(back.centre).toBeNull();
    expect(back.selected).toBe(n.id);
    expect(back.nodes.find((x) => x.id === n.id)!.x).toBeCloseTo(s.nodes.find((x) => x.id === n.id)!.x, 0);
  });
});

// Perf regression (one parametrised test, not per mode): loading a big graph must not block the main thread
// (layout settles incrementally) and dragging a node must keep frames flowing. Thresholds are generous because
// the e2e build is a debug build; the old synchronous settle blocked for seconds there. Generated graphs are seeded
// and served through route interception (never shipped); 0 = the largest example graph.
for (const gen of [0, 1000, 2500, 5000]) {
  test(`perf: ${gen || 'largest example'} graph stays responsive while loading and dragging`, async ({ app, page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => {
      const w = window as any;
      w.__long = [];
      w.__frames = [];
      new PerformanceObserver((l) => { for (const e of l.getEntries()) w.__long.push(e.duration); }).observe({ entryTypes: ['longtask'] });
      let last = 0;
      const f = (t: number) => { if (last) w.__frames.push(t - last); last = t; requestAnimationFrame(f); };
      requestAnimationFrame(f);
    });
    app.backend.maxNodes = 0; // the node cap would trim these graphs
    if (gen) await app.openGenerated(genGraph(gen));
    else await app.openUnsettled(manifest.slice().sort((a: any, b: any) => b.nodeCount - a.nodeCount)[0].id);
    await expect(app.tid('node-count')).toHaveAttribute('data-ready', 'true');
    await page.waitForTimeout(3000); // layout keeps settling in time slices; no snapshot() here (it is heavy)
    const longest = await page.evaluate(() => Math.max(0, ...(window as any).__long));
    expect(longest, 'longest main-thread block while loading (ms)').toBeLessThan(500 * PERF_SLACK);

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
    console.log(`perf ${gen || 'largest'}: load block ${Math.round(longest)}ms, drag frame p50 ${p50.toFixed(1)}ms p95 ${p95.toFixed(1)}ms`);
    expect(p50, 'median drag frame (ms)').toBeLessThan(100 * PERF_SLACK);
    expect(p95, 'p95 drag frame (ms)').toBeLessThan(400 * PERF_SLACK);
  });
}

// Leaving a fixed layout restores the exact inspector node positions (not merely a non-overlapping layout).
for (const fixed of ['radial', 'hierarchical'] as const) {
  test(`${fixed}: returning to inspector restores the previous inspector node positions exactly`, async ({ app }) => {
    await app.open(undefined, 'inspector');
    const before = await app.snap();
    const pos = (s: Snap) => s.nodes.map((n) => [n.id, n.x, n.y] as const);
    const n = await app.pick(before, 3);
    await app.setMode(fixed);
    await select(app, n.id);
    await expectModeLayout(app, fixed);
    expect((await app.snap()).nodes.some((x, i) => Math.abs(x.x - before.nodes[i].x) > 1)).toBe(true); // really moved
    // another selection inside the fixed mode, then a filter, still restore the ORIGINAL positions
    await select(app, app.neighbours(before, n.id)[0]);
    await expectModeLayout(app, fixed);
    await app.setMode('inspector');
    await app.waitStable();
    const after = await app.snap();
    expect(after.layout).toBe('force');
    pos(after).forEach(([id, x, y], i) => {
      expect(id).toBe(before.nodes[i].id);
      expect(x, `${id}.x`).toBeCloseTo(before.nodes[i].x, 6);
      expect(y, `${id}.y`).toBeCloseTo(before.nodes[i].y, 6);
    });
  });
}

// Node cap (`view.max_nodes`, default 1000): a bigger graph is trimmed once at load to the first N ids (case-insensitive
// alphabetical), with a warning banner; the setting applies live.
const alpha = (ids: string[]) => ids.slice().sort((a, b) => (a.toLowerCase() < b.toLowerCase() ? -1 : a.toLowerCase() > b.toLowerCase() ? 1 : a < b ? -1 : 1));
for (const mode of MODES) {
  test(`${mode}: node cap trims to the alphabetically first N ids, warns, and follows the setting live`, async ({ app }) => {
    test.setTimeout(120_000);
    const g = genGraph(1200);
    await app.openGenerated(g);
    await app.waitStable();
    await app.setMode(mode);
    const warn = app.tid('node-limit-warning');
    await expect(warn).toBeVisible();
    await expect(warn).toHaveAttribute('data-total', '1200');
    await expect(warn).toHaveAttribute('data-kept', '1000');
    await expect(warn).toHaveAttribute('data-limit', '1000');
    await expect(warn).toContainText('1000+ nodes encountered');
    await expect(app.tid('node-count')).toHaveAttribute('data-total', '1000');
    const ids = (await app.snap()).nodes.map((n) => n.id);
    expect(ids.slice().sort()).toEqual(alpha(g.nodes.map((n) => n.id)).slice(0, 1000).sort());
    const kept = new Set(ids);
    for (const [a, b] of (await app.snap()).edges) expect(kept.has(a) && kept.has(b)).toBe(true);
    // the banner opens the setting
    await app.tid('node-limit-open').click();
    await expect(app.tid('panel-settings')).toHaveAttribute('data-open', 'true');
    await expect(app.tid('setting-view.max_nodes')).toBeVisible();
    // raising the limit re-trims live; 0 removes the limit and the banner
    // typing alone does not rebuild the graph; Enter (change) commits
    await app.tid('setting-input-view.max_nodes').fill('1100');
    await app.page.waitForTimeout(300);
    await expect(warn).toHaveAttribute('data-kept', '1000');
    await app.tid('setting-input-view.max_nodes').press('Enter');
    await expect(warn).toHaveAttribute('data-kept', '1100');
    await expect(app.tid('node-count')).toHaveAttribute('data-total', '1100');
    await app.tid('setting-input-view.max_nodes').fill('0');
    await app.tid('setting-input-view.max_nodes').press('Enter');
    await expect(warn).toBeHidden();
    await expect(app.tid('node-count')).toHaveAttribute('data-total', '1200');
    await app.tid('setting-input-view.max_nodes').fill('300');
    await app.tid('setting-input-view.max_nodes').press('Enter');
    await expect(warn).toHaveAttribute('data-kept', '300');
    await expect(warn).toHaveAttribute('data-limit', '300');
  });

  test(`${mode}: no node-limit banner when the graph fits the limit`, async ({ app }) => {
    await app.open(undefined, mode);
    await expect(app.tid('node-limit-warning')).toBeHidden();
    await expect(app.tid('setting-view.max_nodes')).toHaveAttribute('data-origin', 'default');
  });
}

// A missing or unparseable `view.max_nodes` (backend version skew) falls back to 1000, never a blank viewer.
for (const [name, patch] of [
  ['missing', (l: any[]) => l.filter((x) => x.key !== 'view.max_nodes')],
  ['unparseable', (l: any[]) => l.map((x) => (x.key === 'view.max_nodes' ? { ...x, value: 'lots' } : x))],
] as const) {
  test(`node cap: ${name} view.max_nodes falls back to the default 1000`, async ({ app }) => {
    test.setTimeout(120_000);
    await app.backend.start();
    await app.page.route((u) => u.pathname === '/gen.json', (r) => r.fulfill({ json: genGraph(1200) }));
    await app.page.route((u) => u.pathname === '/api/config', async (r) => {
      if (r.request().method() !== 'GET') return r.continue();
      const res = await r.fetch();
      const body = await res.json();
      await r.fulfill({ response: res, json: { ...body, settings: patch(body.settings) } });
    });
    await app.page.goto(`${app.backend.url}/?graph=/gen.json`);
    await app.waitStable();
    await expect(app.tid('node-limit-warning')).toHaveAttribute('data-limit', '1000');
    await expect(app.tid('node-count')).toHaveAttribute('data-total', '1000');
  });
}

test('node cap: hierarchical "all" stays fast on a trimmed 1000-node graph', async ({ app }) => {
  test.setTimeout(120_000);
  await app.openGenerated(genGraph(2500));
  await app.waitStable();
  await expect(app.tid('node-limit-warning')).toHaveAttribute('data-kept', '1000');
  await app.setMode('hierarchical');
  const s = await app.snap();
  const n = await app.pick(s, 3);
  await select(app, n.id);
  const t0 = Date.now();
  for (const t of ['hier-up', 'hier-down']) await app.tid(t).evaluate((el: HTMLInputElement) => { el.value = '11'; el.dispatchEvent(new Event('input', { bubbles: true })); });
  await expect(app.tid('hier-up')).toHaveAttribute('data-unlimited', 'true');
  await app.waitStable();
  const ms = Date.now() - t0;
  console.log(`hier all on trimmed 1000 nodes: ${ms}ms (incl. settle polling)`);
  expect(ms, 'hier all settle (ms)').toBeLessThan(15_000);
  expect((await app.snap()).visibleCount).toBeLessThanOrEqual(1000);
});
