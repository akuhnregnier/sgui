// `just screenshot`: renders docs/screenshot.png (and docs/screenshot.stamp) from the test-hooks viewer served by the real `sgui serve`.
// Run with node (type stripping) from e2e/: `node screenshot.ts`. Needs target/e2e-dist and target/debug/sgui (the justfile builds them).
import { chromium } from '@playwright/test';
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const ROOT = resolve(import.meta.dirname, '..');
const root = mkdtempSync(join(tmpdir(), 'sgui-shot-'));
const proc = spawn(join(ROOT, 'target/debug/sgui'), ['serve', join(ROOT, 'example-graphs/03-layered-webapp'), '--addr', '127.0.0.1:0', '--assets', join(ROOT, 'target/e2e-dist')], {
  env: { ...process.env, HOME: root, SGUI_CONFIG_HOME: join(root, 'global'), XDG_CONFIG_HOME: '' },
});
try {
  const url = await new Promise<string>((ok, bad) => {
    let out = '';
    proc.stdout!.on('data', (c) => { out += c; const m = out.match(/listening on (http:\/\/\S+)/); if (m) ok(m[1]); });
    proc.on('exit', (c) => bad(new Error(`sgui exited ${c}`)));
  });
  const browser = await chromium.launch();
  const page = await (await browser.newContext({ viewport: { width: 1400, height: 900 }, deviceScaleFactor: 1, colorScheme: 'light' })).newPage();
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(url);
  const snap = () => page.evaluate(() => (window as any).__sgui.snapshot());
  await page.getByTestId('node-count').and(page.locator('[data-ready=true]')).waitFor();
  await page.getByTestId('mode-inspector').click();
  await page.evaluate(() => (window as any).__sgui.settle());
  // deterministic selection: most connected visible node inside the canvas, ties by id
  const box = (await page.getByTestId('canvas').boundingBox())!;
  const s = await snap();
  const deg = new Map<string, number>();
  for (const [a, b] of s.edges) { deg.set(a, (deg.get(a) ?? 0) + 1); deg.set(b, (deg.get(b) ?? 0) + 1); }
  const pick = s.nodes
    .filter((n: any) => n.visible && n.sx > box.x + 90 && n.sx < box.x + box.width - 90 && n.sy > box.y + 60 && n.sy < box.y + box.height - 60)
    .sort((a: any, b: any) => (deg.get(b.id) ?? 0) - (deg.get(a.id) ?? 0) || (a.id < b.id ? -1 : 1))[0];
  await page.mouse.click(pick.sx, pick.sy);
  await page.mouse.move(box.x + 5, box.y + 5); // park the pointer on empty canvas, then hide hover card and toast
  await page.addStyleTag({ content: '[data-testid=hover-card], [data-testid=toast] { display: none !important; }' });
  await page.evaluate(() => (window as any).__sgui.settle());
  await page.waitForTimeout(300);
  const after = await snap();
  if (after.selected !== pick.id) throw new Error(`selection lost: ${after.selected}`);
  if (errors.length) throw new Error(`page errors: ${errors.join('; ')}`);
  await page.screenshot({ path: join(ROOT, 'docs/screenshot.png') });
  await browser.close();
  writeFileSync(join(ROOT, 'docs/screenshot.stamp'), execFileSync(join(ROOT, 'scripts/screenshot-hash.sh'), { encoding: 'utf8' }));
  console.log(`selected ${pick.id}; wrote docs/screenshot.png and docs/screenshot.stamp`);
} finally {
  proc.kill();
}
