import { expect, test } from 'vitest';
import { PreviewSettings } from '../workbench/script-editor/preview-settings';

test('a param up to the length is limited on a short track and comes back on a longer one', () => {
  const settings = new PreviewSettings();
  const hits = { name: 'hits', min: 0, max: 'length' as const, def: 8, start: 0, end: 0 };
  settings.setLength(4);
  expect([settings.largest(hits), settings.value(hits)]).toEqual([4, 4]);
  settings.setLength(16);
  expect([settings.largest(hits), settings.value(hits)]).toEqual([16, 8]);
  settings.setValue('hits', 12);
  settings.setLength(4);
  expect(settings.value(hits)).toBe(4);
  settings.setLength(16);
  expect(settings.value(hits)).toBe(12);
});
