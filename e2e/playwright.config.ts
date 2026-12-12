import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  workers: 4,
  reporter: [['list']],
  use: { baseURL: 'http://127.0.0.1:8081', viewport: { width: 1400, height: 900 }, colorScheme: 'light' },
  webServer: {
    command: 'just serve-e2e',
    cwd: '..',
    url: 'http://127.0.0.1:8081',
    reuseExistingServer: true,
    timeout: 300_000,
  },
});
