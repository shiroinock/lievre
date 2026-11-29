// Screenshots of compare/ (the React side) for every scheme × theme, at 2× like the GPUI capture.
//   nix develop -c node spikes/gpui/compare/shot.mjs <out dir>
// Chromium comes from the dev shell ($LIEVRE_CHROMIUM), as in `pnpm run test:layout`.
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';
import { mkdirSync } from 'node:fs';
import { createServer } from '../../../packages/react/node_modules/vite/dist/node/index.js';
import { chromium } from '../../../packages/react/node_modules/playwright/index.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const out = resolve(process.argv[2] ?? join(here, '../out'));
mkdirSync(out, { recursive: true });

const server = await createServer({ configFile: join(here, 'vite.config.mjs'), logLevel: 'warn' });
await server.listen();
const browser = await chromium.launch({ executablePath: process.env.LIEVRE_CHROMIUM || undefined });
const page = await browser.newPage({
  viewport: { width: 1200, height: 900 },
  deviceScaleFactor: 2,
});
try {
  for (const scheme of ['lievre', 'slate']) {
    for (const theme of ['paper', 'ink']) {
      await page.goto(`http://127.0.0.1:5191/?scheme=${scheme}&theme=${theme}`);
      await page.evaluate(() => document.fonts.ready);
      // Keyboard first, so the focus ring is the :focus-visible one.
      await page.keyboard.press('Tab');
      await page.locator('[data-focus]').focus();
      const path = join(out, `react-components-${scheme}-${theme}.png`);
      await page.screenshot({ path, fullPage: true });
      console.log(path);
    }
  }
} finally {
  await browser.close();
  await server.close();
}
