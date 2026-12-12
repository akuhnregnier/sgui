import { defineConfig } from '@playwright/test';

// Each test starts its own `sgui serve` on a random port (see fixtures.ts `Backend`); nothing is shared or reused.
export default defineConfig({
  testDir: './tests',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  workers: 4,
  reporter: [['list']],
  use: { viewport: { width: 1400, height: 900 }, colorScheme: 'light' },
});
