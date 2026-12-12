import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { resolve } from 'node:path';
import { test, expect, exampleGraph, type Backend, type App } from '../fixtures';

// Runtime viewer served by the real `sgui serve` backend with temp config dirs and a fake LLM provider.
const LD = 'params.link_distance';

async function open(app: App, b: Backend) {
  await app.page.goto(b.url);
  await app.expand('settings');
  await expect(app.tid('settings-count')).not.toHaveText('0');
}
async function edit(app: App, key: string, value: string, save: 'default' | 'project') {
  const input = app.tid(`setting-input-${key}`);
  if (key === 'theme') await input.selectOption(value);
  else await input.fill(value);
  await app.tid(`setting-${save}-${key}`).click();
  await expect(app.tid('settings-status')).toContainText(`saved ${key}`);
}
const origin = (app: App, key: string) => app.tid(`setting-origin-${key}`);

test('viewer smoke: loads a graph through the file picker', async ({ app, backend }) => {
  await backend.start();
  await open(app, backend);
  await app.tid('graph-file').setInputFiles(exampleGraph());
  await expect(app.tid('node-count')).toHaveAttribute('data-ready', 'true');
  expect(Number(await app.tid('node-count').getAttribute('data-total'))).toBeGreaterThan(0);
  await expect(app.tid('canvas')).toBeVisible();
});

// Regression: a raw specgraph dir (graph.json index + node files in subdirs) must load with its links.
// Fixture dirs live with the core tests: the graph dir itself, and a repo root holding specgraph/.
const fx = (n: string) => resolve(__dirname, '..', '..', 'crates', 'sgui-core', 'tests', 'fixtures', n);
for (const dir of ['specgraph-subdirs', 'repo-root']) {
  test(`viewer auto-loads a specgraph served from ${dir} (no picker, links present)`, async ({ app, backend }) => {
    await backend.start(fx(dir));
    await app.page.goto(backend.url);
    await expect(app.tid('node-count')).toHaveAttribute('data-total', '3');
    // F-01 contains B-01 and B-02 only if the node files' links were read
    await app.setFilter('{"op":"reach","id":"F-01","edge_types":["contains"],"direction":"out"}');
    await expect(app.tid('node-count')).toHaveAttribute('data-visible', '3');
    await app.setFilter('{"op":"reach","id":"B-01","edge_types":["constrains"],"direction":"out"}');
    await expect(app.tid('node-count')).toHaveAttribute('data-visible', '2');
  });
}

test('config persists across server restart; origin shown', async ({ app, backend }) => {
  await backend.start();
  await open(app, backend);
  await expect(origin(app, LD)).toHaveText('default');
  await edit(app, LD, '123', 'project');
  await expect(origin(app, LD)).toHaveText('project');
  await backend.start(); // restart, same dirs
  await open(app, backend);
  await expect(app.tid(`setting-input-${LD}`)).toHaveValue('123');
  await expect(origin(app, LD)).toHaveText('project');
  await expect(app.tid('param-link_distance')).toHaveValue('123'); // applied to the live params
});

test('set as default writes global; project overrides it; other projects inherit the default', async ({ app, backend }) => {
  await backend.start();
  await open(app, backend);
  await edit(app, 'theme', 'dark', 'default');
  await expect(origin(app, 'theme')).toHaveText('global');
  await expect(app.page.locator('html')).toHaveAttribute('data-theme', 'dark');
  await edit(app, 'theme', 'light', 'project');
  await app.page.reload();
  await expect(origin(app, 'theme')).toHaveText('project');
  await expect(app.tid('setting-input-theme')).toHaveValue('light');
  await expect(app.page.locator('html')).toHaveAttribute('data-theme', 'light');
  await backend.start(backend.newProject()); // different project, same global dir
  await open(app, backend);
  await expect(origin(app, 'theme')).toHaveText('global');
  await expect(app.page.locator('html')).toHaveAttribute('data-theme', 'dark');
});

test('fuzzy filter narrows the settings list', async ({ app, backend }) => {
  await backend.start();
  await open(app, backend);
  const all = Number(await app.tid('settings-count').textContent());
  await app.tid('settings-filter').fill('lnkdst');
  await expect(app.tid(`setting-${LD}`)).toBeVisible();
  const n = Number(await app.tid('settings-count').textContent());
  expect(n).toBeLessThan(all);
  await app.tid('settings-filter').fill('zzqqxx');
  await expect(app.tid('settings-count')).toHaveText('0');
  await app.tid('settings-filter').fill('llm model');
  await expect(app.tid('setting-llm.model')).toBeVisible();
  await expect(app.tid(`setting-${LD}`)).toHaveCount(0);
});

const ASK = 'show everything';
async function ask(app: App, b: Backend) {
  await app.tid('graph-file').setInputFiles(exampleGraph());
  await expect(app.tid('node-count')).toHaveAttribute('data-ready', 'true');
  await app.expand('llm');
  await app.tid('llm-input').fill(ASK);
  await app.tid('llm-run').click();
  await expect(app.tid('filter-input')).toHaveValue(/"op":\s*"all"/);
  await expect(app.tid('llm-error')).toHaveText('');
  return b.fake.seen;
}

test('LLM through an OpenAI-compatible provider; key stays masked', async ({ app, backend }) => {
  await backend.start();
  await open(app, backend);
  await edit(app, 'llm.base_url', `${backend.fake.url}/v1`, 'project');
  await edit(app, 'llm.model', 'fake-model', 'project');
  await edit(app, 'llm.api_key', 'sk-super-secret-0042', 'project');
  await expect(app.tid('setting-input-llm.api_key')).toHaveValue('****0042');
  const seen = await ask(app, backend);
  expect(seen[0].path).toBe('/v1/chat/completions');
  expect(seen[0].headers.authorization).toBe('Bearer sk-super-secret-0042');
  expect(seen[0].body.model).toBe('fake-model');
  expect(JSON.stringify(seen[0].body)).toContain(ASK);
  // the key never reaches the browser
  const cfg = await app.page.request.get(`${backend.url}/api/config`);
  expect(await cfg.text()).not.toContain('super-secret');
  expect(await app.page.content()).not.toContain('super-secret');
  await app.page.reload();
  await expect(app.tid('setting-input-llm.api_key')).toHaveValue('****0042');
});

test('LLM through the Anthropic Messages provider', async ({ app, backend }) => {
  await backend.start();
  await open(app, backend);
  await edit(app, 'llm.provider', 'anthropic', 'default');
  await edit(app, 'llm.base_url', backend.fake.url, 'default');
  await edit(app, 'llm.api_key', 'anthropic-key-9999', 'default');
  const seen = await ask(app, backend);
  expect(seen[0].path).toBe('/v1/messages');
  expect(seen[0].headers['x-api-key']).toBe('anthropic-key-9999');
  expect(seen[0].headers['anthropic-version']).toBeTruthy();
  expect(seen[0].body.messages[0].content).toContain(ASK);
  expect(typeof seen[0].body.system).toBe('string');
});

test('LLM through a user-defined provider from the config file (key from env var)', async ({ app, backend }) => {
  const project = backend.newProject();
  writeFileSync(join(project, '.sgui/config.toml'), `[llm]
provider = "mine"

[providers.mine]
kind = "openai"
base_url = "${backend.fake.url}/v1"
model = "mine-model"
`);
  await backend.start(project);
  await open(app, backend);
  await expect(app.tid('setting-input-llm.provider')).toHaveValue('mine');
  const seen = await ask(app, backend);
  expect(seen[0].body.model).toBe('mine-model');
});
