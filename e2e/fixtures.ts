import { test as base, expect, type Page } from '@playwright/test';
import { spawn, type ChildProcess } from 'node:child_process';
import { mkdtempSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export interface SNode { id: string; type: string; shape: string; x: number; y: number; r: number; sx: number; sy: number; visible: boolean }
export interface Snap {
  ready: boolean; nodes: SNode[]; edges: [string, string, string][]; overlaps: number;
  settled: boolean; selected: string | null; visibleCount: number; k: number;
  mode: string; layout: string; rowYs: number[]; rowLevels: number[]; depth: number; bundled: boolean; bundleOn: boolean; rings: number; ringRadii: number[]; centre: string | null;
}

const ROOT = resolve(__dirname, '..');
/** The bundled example graphs double as test projects: `sgui serve example-graphs/<id>`. */
export const exampleDir = (id: string) => resolve(ROOT, 'example-graphs', id);
export const manifest: any[] = JSON.parse(readFileSync(resolve(ROOT, 'web', 'example-graphs', 'manifest.json'), 'utf8'));
export const MODES = ['inspector', 'radial', 'hierarchical'] as const;
export type Mode = (typeof MODES)[number];
/** Default graph for UI tests: layered web app, with layer-sourced constraints. */
/** This repo's own specgraph (a real, irregular graph; the project dir for `sgui serve`). */
export const OWN_SPECGRAPH = resolve(ROOT, 'specgraph');
export const DEFAULT_GRAPH = '03-layered-webapp';

export class App {
  constructor(public page: Page, public backend: Backend) {}
  tid(id: string) { return this.page.getByTestId(id); }

  /** Serve example graph `graph` (a project dir) through the real `sgui serve`, open the viewer in `mode`, wait until stable. */
  async open(graph = DEFAULT_GRAPH, mode?: Mode, dir = exampleDir(graph)) {
    await this.openUnsettled(graph, dir);
    await this.waitStable();
    if (mode) await this.setMode(mode);
  }
  /** Like `open` but returns as soon as the page is loaded, without waiting for the layout to settle (perf tests measure that phase). */
  async openUnsettled(graph = DEFAULT_GRAPH, dir = exampleDir(graph)) {
    await this.backend.start(dir);
    await this.page.goto(this.backend.url);
  }
  async setMode(mode: Mode) {
    if ((await this.tid('mode-toggle').getAttribute('data-mode')) !== mode) await this.tid(`mode-${mode}`).click();
    await expect(this.tid('app')).toHaveAttribute('data-mode', mode);
    await this.waitStable();
  }
  /** Open a collapsed panel (no-op if open). */
  async expand(id: string) {
    if ((await this.tid(`panel-${id}`).getAttribute('data-open')) === 'false') await this.tid(`panel-toggle-${id}`).click();
  }
  /** Serve a generated graph (bundle JSON) through `?graph=` with no project (route interception, nothing on disk). */
  async openGenerated(graph: object) {
    await this.backend.start();
    await this.page.route((u) => u.pathname === '/gen.json', (r) => r.fulfill({ json: graph }));
    await this.page.goto(`${this.backend.url}/?graph=/gen.json`);
  }
  /** Re-open (new server) the first example graph whose manifest `hasConstraints` equals `has`, or whose id starts with `has`. */
  async useGraph(has: boolean | string, mode?: Mode): Promise<string> {
    const e = manifest.find((g: any) => (typeof has === 'string' ? g.id.startsWith(has) : !!g.hasConstraints === has));
    expect(e, `graph ${has}`).toBeTruthy();
    await this.open(e.id, mode);
    return e.id;
  }
  /** Visible nodes that can be clicked: inside the canvas (with margin). */
  async clickable(s: Snap, margin = 40): Promise<SNode[]> {
    const box = (await this.tid('canvas').boundingBox())!;
    return s.nodes.filter((n) => n.visible && n.sx > box.x + margin && n.sx < box.x + box.width - margin && n.sy > box.y + 30 && n.sy < box.y + box.height - 30);
  }
  /** Click visible nodes (fresh positions each time) until `sel` matches something in the panel; returns the node id. */
  async findNodeWith(sel: string): Promise<string | null> {
    for (const id of (await this.clickable(await this.snap())).map((n) => n.id)) {
      const n = (await this.clickable(await this.snap())).find((x) => x.id === id);
      if (!n) continue;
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
  /** A node comfortably inside the canvas, preferring many neighbours. */
  async pick(s: Snap, minDegree = 1): Promise<SNode> {
    const ok = await this.clickable(s, 90);
    ok.sort((a, b) => this.neighbours(s, b.id).length - this.neighbours(s, a.id).length);
    const n = ok.find((n) => this.neighbours(s, n.id).length >= minDegree) ?? ok[0];
    expect(n, 'a pickable node').toBeTruthy();
    return n;
  }
  async setFilter(json: string) {
    await this.expand('filter');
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
  /** `view.max_nodes` written to the global config before each start (the supported route; undefined = server default 1000). */
  maxNodes?: number;
  fake = new FakeProvider();
  url = '';
  private proc?: ChildProcess;
  newProject() { this.project = mkdtempSync(join(this.root, 'project-')); mkdirSync(join(this.project, '.sgui')); return this.project; }
  async start(project = this.project || this.newProject()) {
    await this.stop();
    this.project = project;
    if (this.maxNodes !== undefined) {
      mkdirSync(this.globalDir, { recursive: true });
      writeFileSync(join(this.globalDir, 'config.toml'), `[view]\nmax_nodes = ${this.maxNodes}\n`);
    }
    const bin = resolve(__dirname, '..', 'target', 'debug', 'sgui');
    const p = spawn(bin, ['serve', project, '--addr', '127.0.0.1:0', '--assets', process.env.SGUI_E2E_ASSETS ?? resolve(__dirname, '..', 'target', 'e2e-dist')], {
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

export const test = base.extend<{ app: App; mockLlm: { reply: (dsl: object) => void; script: (replies: string[]) => void; fail: (message: string) => void; requests: string[] }; backend: Backend }>({
  app: async ({ page, backend }, use) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await use(new App(page, backend));
    expect(errors, 'uncaught page errors').toEqual([]);
  },
  // Intercepts `/api/llm` (the api.rs boundary) so tests do not need a configured provider.
  mockLlm: async ({ page }, use) => {
    let dsl: object = { op: 'all' };
    let scripted: string[] = [];
    let failure: string | null = null;
    const requests: string[] = [];
    await page.route('**/api/llm', async (route) => {
      requests.push(route.request().postData() ?? '');
      if (failure !== null) {
        await route.fulfill({ status: 502, contentType: 'application/json', body: JSON.stringify({ error: failure }) });
        return;
      }
      // scripted raw replies are consumed first (e.g. an invalid one to force a repair), then the fenced `reply` filter
      const text = scripted.length ? scripted.shift()! : 'Here you go:\n```json\n' + JSON.stringify(dsl) + '\n```';
      await route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ text, model: 'mock-model' }) });
    });
    await use({ reply: (d) => { dsl = d; }, script: (r) => { scripted = [...r]; }, fail: (m) => { failure = m; }, requests });
  },
  // Real `sgui serve` (viewer built with test hooks) on temp HOME/config dirs, plus a fake LLM provider.
  backend: async ({}, use) => {
    const b = new Backend();
    await b.fake.listen();
    await use(b);
    await b.stop();
    b.fake.server.close();
  },
});
export { expect };
