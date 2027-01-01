import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';

import { buildModel } from './model/build.ts';

const MODULE = 'modules/tool/digikit/snapshots';
const TEXT = 'runtime/apps/ui-components/src/text.c';
const sources = (...names: string[]) => names.map((name) => `${MODULE}/src/c/${name}.c`);

/** The parts under the page and EDIT: the knob list, the way back, the store and on and off. */
const CORE = [
  'knob/knob_list',
  'knob/knob_code',
  'way_back/way_back',
  'way_back/way_back_code',
  'way_back/recall',
  'store/snapshot_store',
  'snapshot/work',
  'snapshot/current_way_back',
  'snapshot/snapshots',
  'morph/morph',
  'morph/morph_blend',
  'morph/morph_choice',
  'morph/morph_plan',
];
/** And what EDIT adds. */
const EDIT = ['edit/knob_values', 'edit/edit', 'edit/edit_session', 'line/snapshot_words'];
const PAGE = ['page/snapshot_page', 'page/page_menu', 'page/page_changes', 'menu/panel_menu', 'copy/snapshot_clipboard', 'snapshot/saved_place'];
/** And the opened snapshot, with the fake of the list of a focus. */
const OPENED = ['opened/opened_snapshot', 'opened/knob_rows', 'opened/knob_text', 'menu/panel_menu', 'snapshot/saved_place'];
const FAKE_FOCUS = 'sdk/tests/host/fake_focus.c';
/** The page and the opened snapshot as one view takes its keys. */
const SCREENS = [...new Set([...PAGE, ...OPENED, 'morph/morph_page', 'keys/clip_keys', 'page/snapshot_screens', 'line/snapshot_words'])];

/** Builds a driver of this folder with the sources it names and runs it; a failed check of a driver aborts it. */
function run(driver: string, more: readonly string[], args: readonly string[] = [], optimize?: string) {
  const harness = buildCHarness({
    sources: [`${MODULE}/tests/${driver}`, ...more],
    includes: ['sdk/include'],
    warnings: ['-Wall', '-Wextra', '-Werror', '-Wno-unknown-pragmas'],
    ...(optimize ? { optimize } : {}),
  });
  expect(harness.run({ timeoutMs: 180_000, args: [...args] }).status).toBe(0);
}

test('a list of knobs and its saved bytes, whole and broken', () => {
  run('code-driver.c', sources('knob/knob_list', 'knob/knob_code'));
}, 120_000);

test('the key of a snapshot: on, off, a turned knob, another snapshot, another kit, what is not known', () => {
  run('press-driver.c', [...sources(...CORE), TEXT]);
}, 120_000);

test('MORPH: the blend and a choice, a move and its off, one thing on, the pass of the parameter', () => {
  run('morph-driver.c', [...sources(...CORE), TEXT]);
}, 120_000);

test('a replaced sound: off leaves its track, the next on takes it, the marks, MORPH, and an off that cannot write', () => {
  run('replaced-driver.c', [...sources(...CORE), TEXT]);
}, 120_000);

test('the way back in the project: one part and two, each write refused or cut off, a full project', () => {
  run('store-driver.c', [...sources(...CORE), TEXT]);
}, 120_000);

test('the page of the 16: the cursor, what each place holds, YES, the menu and the line', () => {
  run('page-driver.c', [...sources(...CORE, ...PAGE, 'line/snapshot_words'), TEXT]);
}, 120_000);

test('an opened snapshot: its knobs by track, one track, REMOVE, and a change of a place that is on', () => {
  run('opened-driver.c', [...sources(...CORE, ...OPENED), FAKE_FOCUS, TEXT]);
}, 120_000);

test('the screens of the view: FUNC + REC, STOP and PLAY, what follows a key, a refusal, another project', () => {
  run('screens-driver.c', [...sources(...CORE, ...SCREENS), FAKE_FOCUS, TEXT]);
}, 120_000);

test('the EDIT of a snapshot: save, cancel, a new sound, recording, another pattern and project, refusals', () => {
  run('edit-driver.c', [...sources(...CORE, ...EDIT), TEXT]);
}, 120_000);

test('the header line and the key of a snapshot: a note over a source, on the page or over the screen', () => {
  run('line-driver.c', [...sources(...CORE, ...EDIT, 'line/header_state', 'keys/slot_key'), TEXT]);
}, 120_000);

test('the model: all sequences of two operations, those that once found a fault and seeded long ones keep the invariants', () => {
  expect(buildModel().run({ timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);

test('the model with a way back in two parts: the same invariants', () => {
  expect(buildModel('small').run({ args: ['2000'], timeoutMs: 60_000 }).status).toBe(0);
}, 120_000);
