import { test as base, expect, type Page } from '@playwright/test';
import { spawn, type ChildProcess } from 'node:child_process';
import { mkdtempSync, mkdirSync, readdirSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export interface SNode { id: string; type: string; x: number; y: number; r: number; sx: number; sy: number; visible: boolean }
export interface Snap {
  ready: boolean; nodes: SNode[]; edges: [string, string, string][]; overlaps: number;
  settled: boolean; selected: string | null; visibleCount: number; k: number;
}

export class App {
  constructor(public page: Page) {}
  tid(id: string) { return this.page.getByTestId(id); }

  /** Open a variant and wait until the graph is loaded and the layout has stopped moving. */
  async open(variant: string) {
    await this.page.goto(`/#${variant}`);
    await this.waitStable();
  }
  /** Switch to the first example graph whose manifest `hasConstraints` equals `has`; returns its id. */
  async useGraph(has: boolean | string): Promise<string> {
    const m = await (await this.page.request.get('/example-graphs/manifest.json')).json();
    const e = (Array.isArray(m) ? m : m.graphs).find((g: any) => (typeof has === 'string' ? g.id.startsWith(has) : !!g.hasConstraints === has));
    expect(e, `graph ${has}`).toBeTruthy();
    await this.tid('graph-select').selectOption(e.id);
    await expect(this.tid('app')).toHaveAttribute('data-graph', e.id);
    await this.waitStable();
    return e.id;
  }
  /** Click visible nodes (fresh positions each time) until `sel` matches something in the panel; returns the node id. */
  async findNodeWith(sel: string): Promise<string | null> {
    const box = (await this.tid('canvas').boundingBox())!;
    const inside = (n: SNode) => n.visible && n.sx > box.x + 40 && n.sx < box.x + box.width - 40 && n.sy > box.y + 30 && n.sy < box.y + box.height - 30;
    for (const id of (await this.snap()).nodes.filter(inside).map((n) => n.id)) {
      const n = (await this.snap()).nodes.find((x) => x.id === id)!;
      if (!inside(n)) continue;
      await this.page.mouse.click(n.sx, n.sy);
      if ((await this.snap()).selected === id && (await this.page.locator(sel).count())) return id;
    }
    return null;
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


export interface Seen { path: string; headers: Record<string, string | string[] | undefined>; body: any }

/** Fake provider speaking the OpenAI chat-completions and Anthropic messages wire formats. */
export class FakeProvider {
  seen: Seen[] = [];
  server: Server;
  url = '';
  constructor(public text = '{"op":"all"}') {
    this.server = createServer((req, res) => {
      let raw = '';
      req.on('data', (c) => (raw += c));
      req.on('end', () => {
        this.seen.push({ path: req.url ?? '', headers: req.headers, body: JSON.parse(raw || '{}') });
        res.setHeader('content-type', 'application/json');
        res.end(JSON.stringify((req.url ?? '').endsWith('/messages')
          ? { content: [{ type: 'text', text: this.text }] }
          : { choices: [{ message: { content: this.text } }] }));
      });
    });
  }
  listen() {
    return new Promise<void>((ok) => this.server.listen(0, '127.0.0.1', () => {
      this.url = `http://127.0.0.1:${(this.server.address() as any).port}`;
      ok();
    }));
  }
}

/** `sgui serve` on temp project + global config dirs; `start()` can be repeated (restart) or pointed at a new project dir. */
export class Backend {
  root = mkdtempSync(join(tmpdir(), 'sgui-e2e-'));
  globalDir = join(this.root, 'global');
  project = '';
  fake = new FakeProvider();
  url = '';
  private proc?: ChildProcess;
  newProject() { this.project = mkdtempSync(join(this.root, 'project-')); mkdirSync(join(this.project, '.sgui')); return this.project; }
  async start(project = this.project || this.newProject()) {
    await this.stop();
    this.project = project;
    const bin = resolve(__dirname, '..', 'target', 'debug', 'sgui');
    const p = spawn(bin, ['serve', project, '--addr', '127.0.0.1:0', '--assets', resolve(__dirname, '..', 'crates', 'sgui-web', 'dist')], {
      env: { ...process.env, HOME: this.root, SGUI_CONFIG_HOME: this.globalDir, XDG_CONFIG_HOME: '' },
    });
    this.proc = p;
    this.url = await new Promise<string>((ok, bad) => {
      let out = '';
      p.stdout!.on('data', (c) => { out += c; const m = out.match(/listening on (http:\/\/\S+)/); if (m) ok(m[1]); });
      p.on('exit', (c) => bad(new Error(`sgui exited ${c} (run \`just build-server build-viewer\`)`)));
    });
  }
  async stop() {
    const p = this.proc;
    this.proc = undefined;
    if (!p) return;
    await new Promise<void>((ok) => { p.once('exit', () => ok()); p.kill(); });
  }
}
/** Example graph bundle for the file picker. */
export const exampleGraph = () => resolve(__dirname, '..', 'web', 'example-graphs', readdirSync(resolve(__dirname, '..', 'web', 'example-graphs')).filter((f) => f.endsWith('.json') && f !== 'manifest.json').sort()[0]);

export const test = base.extend<{ app: App; mockLlm: { reply: (dsl: object) => void; requests: string[] }; backend: Backend }>({
  app: async ({ page }, use) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await use(new App(page));
    expect(errors, 'uncaught page errors').toEqual([]);
  },
  // Intercepts `/api/llm` (the api.rs boundary) so the demo (served without a backend) can ask the "LLM".
  mockLlm: async ({ page }, use) => {
    let dsl: object = { op: 'all' };
    const requests: string[] = [];
    await page.route('**/api/llm', async (route) => {
      requests.push(route.request().postData() ?? '');
      await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ text: 'Here you go:\n```json\n' + JSON.stringify(dsl) + '\n```' }) });
    });
    await use({ reply: (d) => { dsl = d; }, requests });
  },
  // Real `sgui serve` (viewer build) on temp HOME/config dirs, plus a fake LLM provider.
  backend: async ({}, use) => {
    const b = new Backend();
    await b.fake.listen();
    await use(b);
    await b.stop();
    b.fake.server.close();
  },
});
export { expect };
