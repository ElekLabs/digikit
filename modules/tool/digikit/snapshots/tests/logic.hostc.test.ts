import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';

const MODULE = 'modules/tool/digikit/snapshots';
const TEXT = 'runtime/apps/ui-components/src/text.c';
const sources = (...names: string[]) => names.map((name) => `${MODULE}/src/c/${name}.c`);

/** Builds a driver of this folder with the sources it names and runs it; a failed check of a driver aborts it. */
function run(driver: string, more: readonly string[]) {
  const harness = buildCHarness({
    sources: [`${MODULE}/tests/${driver}`, ...more],
    includes: ['sdk/include'],
    warnings: ['-Wall', '-Wextra', '-Werror', '-Wno-unknown-pragmas'],
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}

test('a list of knobs and its saved bytes, whole and broken', () => {
  run('code-driver.c', sources('knob_list', 'knob_code'));
}, 120_000);

test('the key of a snapshot: on, off, a turned knob, another snapshot, another kit, a refusal', () => {
  run('press-driver.c', sources('knob_list', 'knob_code', 'way_back', 'recall', 'snapshot_store', 'snapshots'));
}, 120_000);

test('the page of the 16: the cursor, what each place holds, YES, the menu and the line', () => {
  run('page-driver.c', [...sources('knob_list', 'knob_code', 'way_back', 'recall', 'snapshot_store', 'snapshots', 'snapshot_page'), TEXT]);
}, 120_000);

test('the EDIT of a snapshot: save, cancel, another pattern, a break, the 48th knob, refusals and its texts', () => {
  const edit = sources('knob_list', 'knob_code', 'way_back', 'recall', 'snapshot_store', 'snapshots', 'own_values', 'edit', 'snapshot_words');
  run('edit-driver.c', [...edit, TEXT]);
}, 120_000);
