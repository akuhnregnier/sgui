import { defineConfig } from '@playwright/test';
import { resolve } from 'node:path';

// Lean project: the exact RELEASE viewer `just build` / `just serve` ship (no test hooks), served by the real `sgui serve`.
// `just test-e2e-release` builds it into target/rel-dist first.
process.env.SGUI_E2E_ASSETS = resolve(__dirname, '..', 'target', 'rel-dist');
export default defineConfig({
  testDir: './tests',
  testMatch: 'release.spec.ts',
  timeout: 60_000,
  expect: { timeout: 15_000 },
  fullyParallel: true,
  workers: 2,
  retries: process.env.CI ? 2 : 0, // shared runners are noisy (perf thresholds are tuned on a laptop)
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : [['list']],
  use: { viewport: { width: 1400, height: 900 }, colorScheme: 'light' },
});
