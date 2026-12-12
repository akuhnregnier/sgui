import { test as base, expect, type Page } from '@playwright/test';

export interface SNode { id: string; type: string; x: number; y: number; r: number; sx: number; sy: number; visible: boolean }
export interface Snap {
  ready: boolean; nodes: SNode[]; edges: [string, string, string][]; overlaps: number;
  settled: boolean; selected: string | null; visibleCount: number; k: number;
}

export const MOCK_LLM_URL = 'http://mock-llm.test/v1';

export class App {
  constructor(public page: Page) {}
  tid(id: string) { return this.page.getByTestId(id); }

  /** Open a variant and wait until the graph is loaded and the layout has stopped moving. */
  async open(variant: string) {
    await this.page.goto(`/#${variant}`);
    await this.waitStable();
  }
  async snap(): Promise<Snap> {
    return this.page.evaluate(() => (window as any).__sgui.snapshot());
  }
  async waitStable() {
    await expect(this.tid('node-count')).toHaveAttribute('data-ready', 'true');
    await expect.poll(async () => {
      const a = await this.snap();
      await this.page.waitForTimeout(120);
      const b = await this.snap();
      return a.settled && a.ready && a.nodes.length > 0 && a.nodes.every((n, i) => Math.abs(n.sx - b.nodes[i].sx) < 0.5);
    }, { timeout: 30_000 }).toBe(true);
  }
  neighbours(s: Snap, id: string) {
    return [...new Set(s.edges.flatMap(([a, b]) => (a === id ? [b] : b === id ? [a] : [])).filter((x) => x !== id))];
  }
  /** A node comfortably inside the canvas (not under the arrows), preferring many neighbours. */
  async pick(s: Snap, minDegree = 1): Promise<SNode> {
    const box = (await this.tid('canvas').boundingBox())!;
    const ok = s.nodes.filter((n) => n.visible && n.sx > box.x + 90 && n.sx < box.x + box.width - 90 && n.sy > box.y + 30 && n.sy < box.y + box.height - 30);
    ok.sort((a, b) => this.neighbours(s, b.id).length - this.neighbours(s, a.id).length);
    const n = ok.find((n) => this.neighbours(s, n.id).length >= minDegree) ?? ok[0];
    expect(n, 'a pickable node').toBeTruthy();
    return n;
  }
  async setFilter(json: string) {
    await this.tid('filter-input').fill(json);
    await this.tid('filter-apply').click();
  }
}

export const test = base.extend<{ app: App; mockLlm: { reply: (dsl: object) => void; requests: string[] } }>({
  app: async ({ page }, use) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await use(new App(page));
    expect(errors, 'uncaught page errors').toEqual([]);
  },
  // Intercepts the OpenAI-compatible endpoint at the api.rs boundary; the app is pointed at it via localStorage.
  mockLlm: async ({ page }, use) => {
    let dsl: object = { op: 'all' };
    const requests: string[] = [];
    await page.addInitScript((endpoint) => {
      const cur = JSON.parse(localStorage.getItem('sgui.settings') ?? '{}');
      localStorage.setItem('sgui.settings', JSON.stringify({ ...cur, llm: { endpoint, key: 'k', model: 'mock' } }));
    }, MOCK_LLM_URL);
    await page.route(`${MOCK_LLM_URL}/**`, async (route) => {
      const cors = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'access-control-allow-methods': 'POST, OPTIONS' };
      if (route.request().method() === 'OPTIONS') return route.fulfill({ status: 204, headers: cors });
      requests.push(route.request().postData() ?? '');
      await route.fulfill({
        status: 200, contentType: 'application/json', headers: cors,
        body: JSON.stringify({ choices: [{ message: { role: 'assistant', content: 'Here you go:\n```json\n' + JSON.stringify(dsl) + '\n```' } }] }),
      });
    });
    await use({ reply: (d) => { dsl = d; }, requests });
  },
});
export { expect };
