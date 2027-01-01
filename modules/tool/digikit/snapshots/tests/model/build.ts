import { buildCHarness } from '@digi/test-support/c-harness';

/** The model of the snapshots (model.c) as a program on the host: what the unit run and the integration run build. */
const MODULE = 'modules/tool/digikit/snapshots';
const PARTS = [
  'knob/knob_list',
  'knob/knob_code',
  'way_back/way_back',
  'way_back/way_back_code',
  'way_back/recall',
  'store/snapshot_store',
  'snapshot/work',
  'snapshot/snapshots',
  'snapshot/saved_place',
  'morph/morph',
  'morph/morph_blend',
  'morph/morph_choice',
  'morph/morph_plan',
  'morph/morph_page',
  'edit/knob_values',
  'edit/edit',
  'edit/edit_session',
  'line/snapshot_words',
  'page/snapshot_page',
  'page/page_menu',
  'page/page_changes',
  'page/snapshot_screens',
  'menu/panel_menu',
  'copy/snapshot_clipboard',
  'opened/opened_snapshot',
  'opened/knob_rows',
  'opened/knob_text',
  'keys/clip_keys',
  'keys/slot_key',
];

export function buildModel() {
  return buildCHarness({
    sources: [
      ...['model', 'world', 'subject'].map((name) => `${MODULE}/tests/model/${name}.c`),
      ...PARTS.map((name) => `${MODULE}/src/c/${name}.c`),
      'sdk/tests/host/fake_focus.c',
      'runtime/apps/ui-components/src/text.c',
    ],
    includes: ['sdk/include'],
    warnings: ['-Wall', '-Wextra', '-Werror', '-Wno-unknown-pragmas'],
    optimize: '-O2',
  });
}
