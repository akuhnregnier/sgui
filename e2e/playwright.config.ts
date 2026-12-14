import { defineConfig } from '@playwright/test';

// Each test starts its own `sgui serve` on a random port (see fixtures.ts `Backend`); nothing is shared or reused.
export default defineConfig({
  testDir: './tests',
  testIgnore: 'release.spec.ts', // runs only via playwright.release.config.ts against the release viewer
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  workers: 4,
  retries: process.env.CI ? 2 : 0, // shared runners are noisy (perf thresholds are tuned on a laptop)
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : [['list']],
  use: { viewport: { width: 1400, height: 900 }, colorScheme: 'light' },
});
