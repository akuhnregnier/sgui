// Runs against the RELEASE viewer (no test hooks, `just test-e2e-release`), the build users get from `just build`/`just serve`.
// Only the DOM contract is used; real browser-level key events go through CDP `Input.dispatchKeyEvent`.
import { test, expect, exampleDir, DEFAULT_GRAPH } from '../fixtures';
import type { Page } from '@playwright/test';

const KEYS: Record<string, [string, number]> = { '1': ['Digit1', 49], '2': ['Digit2', 50], j: ['KeyJ', 74] };

test.describe('release viewer', () => {
  test.beforeEach(async ({ backend, page }) => {
    await backend.start(exampleDir(DEFAULT_GRAPH));
    await page.goto(backend.url);
    await expect(page.getByTestId('node-count')).toHaveAttribute('data-ready', 'true');
    expect(await page.evaluate(() => (window as any).__sgui), 'no test hooks in the release build').toBeUndefined();
  });
  const mode = (page: Page) => page.getByTestId('app').getAttribute('data-mode');
  /** A trusted browser-level key press as the OS delivers it: rawKeyDown + char + keyUp, with code and virtual key code. */
  async function cdpKey(page: Page, k: string, modifiers = 0) {
    const c = await page.context().newCDPSession(page);
    const [code, vk] = KEYS[k];
    await c.send('Input.dispatchKeyEvent', { type: 'keyDown', key: k, code, windowsVirtualKeyCode: vk, text: modifiers ? undefined : k, modifiers });
    await c.send('Input.dispatchKeyEvent', { type: 'keyUp', key: k, code, windowsVirtualKeyCode: vk, modifiers });
    await c.detach();
  }

  test('keys 1/2 switch modes with real key events (CDP and keyboard.press), from the initial focus', async ({ page }) => {
    expect(await page.evaluate(() => document.activeElement?.tagName)).toBe('BODY');
    await cdpKey(page, '2');
    await expect.poll(() => mode(page)).toBe('radial');
    await cdpKey(page, '1');
    await expect.poll(() => mode(page)).toBe('inspector');
    await page.keyboard.press('2');
    await expect.poll(() => mode(page)).toBe('radial');
    await page.keyboard.press('Digit1');
    await expect.poll(() => mode(page)).toBe('inspector');
  });

  test('keys 1/2 work with focus on the toggle button itself, repeats and rapid presses', async ({ page }) => {
    await page.getByTestId('mode-radial').click();
    await expect.poll(() => mode(page)).toBe('radial');
    expect(await page.evaluate(() => document.activeElement?.getAttribute('data-testid'))).toBe('mode-radial');
    await cdpKey(page, '1');
    await expect.poll(() => mode(page)).toBe('inspector');
    await page.keyboard.down('2'); await page.keyboard.down('2'); await page.keyboard.up('2');
    await expect.poll(() => mode(page)).toBe('radial');
    for (let i = 0; i < 9; i++) await page.keyboard.press(i % 2 ? '1' : '2');
    await expect.poll(() => mode(page)).toBe('radial');
    await page.keyboard.press('1');
    await expect.poll(() => mode(page)).toBe('inspector');
  });

  test('Ctrl+J focuses the Ask input (reveals collapsed sidebar and panel)', async ({ page }) => {
    await page.getByTestId('sidebar-toggle-left').click();
    await expect(page.getByTestId('sidebar-left')).toHaveAttribute('data-collapsed', 'true');
    await cdpKey(page, 'j', 2);
    await expect(page.getByTestId('sidebar-left')).toHaveAttribute('data-collapsed', 'false');
    await expect(page.getByTestId('panel-llm')).toHaveAttribute('data-open', 'true');
    await expect(page.getByTestId('llm-input')).toBeFocused();
  });

  test('static assets are served no-cache', async ({ backend, page }) => {
    const r = await page.request.get(backend.url + '/');
    expect(r.headers()['cache-control']).toBe('no-cache');
  });
});
