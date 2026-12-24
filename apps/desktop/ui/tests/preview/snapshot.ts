// A screenshot of the preview page against a checked-in PNG (tests/preview/__screenshots__/NAME.png), compared with pixelmatch. The page is
// frozen first (no animation, no transition, no caret) and what changes with the clock or the generated module data is hidden: the
// status bar's readings, the side panel's figures, the canvases (the device screen, the meters), the log entries and their count.
// It fails when more than MAX_DIFFERENT pixels differ (anti-aliasing is not counted); the diff picture goes to
// out/runs/preview-shots/ and its path is in the message.
//
// A baseline is rewritten when the file runs with UPDATE_SCREENSHOTS=1 (the worker does not see vitest's -u):
//   UPDATE_SCREENSHOTS=1 pnpm exec vitest run --config vitest.host.config.ts --project desktop-preview-integration screenshots
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import pixelmatch from 'pixelmatch';
import { PNG } from 'pngjs';
import { expect } from 'vitest';
import type { PreviewPage } from './preview';

const here = dirname(fileURLToPath(import.meta.url));
const BASELINES = join(here, '__screenshots__');
const FAILED = join(here, '../../../../../out/runs/preview-shots');
/** Pixelmatch's colour distance (0 to 1) above which a pixel differs. */
const THRESHOLD = 0.1;
/** Pixels that may differ before the picture fails. */
const MAX_DIFFERENT = 50;

/** Freeze the page and hide what changes with the clock. */
export async function freeze(p: PreviewPage) {
  await p.eval(`(() => {
    const style = document.createElement('style');
    style.textContent = '*, *::before, *::after { animation: none !important; transition: none !important; caret-color: transparent !important; } canvas, [data-testid="status-bar"] > *, .side-col .card-body > *, .log-list, [data-testid="log-count"] { visibility: hidden !important; }';
    document.head.append(style);
  })()`);
}

/** The page equals its baseline `name`. */
export async function expectScreenshot(p: PreviewPage, name: string) {
  const file = join(BASELINES, `${name}.png`);
  const shot = await p.screenshot();
  if (process.env.UPDATE_SCREENSHOTS) {
    mkdirSync(BASELINES, { recursive: true });
    writeFileSync(file, shot);
    return;
  }
  expect(existsSync(file), `no baseline ${file}: run with UPDATE_SCREENSHOTS=1`).toBe(true);
  const want = PNG.sync.read(readFileSync(file));
  const got = PNG.sync.read(shot);
  if (got.width !== want.width || got.height !== want.height) {
    mkdirSync(FAILED, { recursive: true });
    const out = join(FAILED, `${name}.actual.png`);
    writeFileSync(out, shot);
    expect.fail(
      `${name}: size ${got.width}x${got.height}, baseline ${want.width}x${want.height}; actual picture: ${out}`,
    );
  }
  const diff = new PNG({ width: want.width, height: want.height });
  const different = pixelmatch(want.data, got.data, diff.data, want.width, want.height, { threshold: THRESHOLD });
  if (different <= MAX_DIFFERENT) return;
  mkdirSync(FAILED, { recursive: true });
  const out = join(FAILED, `${name}.diff.png`);
  writeFileSync(out, PNG.sync.write(diff));
  expect.fail(`${name}: ${different} pixels differ (at most ${MAX_DIFFERENT}); diff picture: ${out}`);
}
