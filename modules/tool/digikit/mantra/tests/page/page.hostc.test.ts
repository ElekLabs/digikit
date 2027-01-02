import { expect, test } from 'vitest';
import { buildMantra, TEXT_SOURCES } from '../build-harness.ts';

test.each([
  ['the knob cells of the device page', 'mantra_cells'],
  ['the title of the device page', 'page_title'],
  ['the row of steps of the device page', 'mantra_steps'],
])('%s', (_, owner) => {
  const harness = buildMantra({ driver: `page/${owner}-driver.c`, folders: ['page', 'generator'], except: ['page/mantra_page.c'], sources: TEXT_SOURCES });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
