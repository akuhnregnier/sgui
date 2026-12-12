import { defineConfig } from '@playwright/test';

// One random port per run (workers inherit the env var), so stale servers / other worktrees are never reused.
process.env.SGUI_E2E_PORT ??= String(20000 + Math.floor(Math.random() * 20000));
const url = `http://127.0.0.1:${process.env.SGUI_E2E_PORT}`;

export default defineConfig({
  testDir: './tests',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  workers: 4,
  reporter: [['list']],
  use: { baseURL: url, viewport: { width: 1400, height: 900 }, colorScheme: 'light' },
  webServer: {
    command: `just serve-e2e ${process.env.SGUI_E2E_PORT}`,
    cwd: '..',
    url,
    reuseExistingServer: false,
    timeout: 300_000,
  },
});
