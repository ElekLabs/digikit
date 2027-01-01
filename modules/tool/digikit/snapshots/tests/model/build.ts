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
  'snapshot/current_way_back',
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

/** Parts so small that the model's way backs are in two of them; the settings of the fake take the second one, which is then long. */
const SMALL_PARTS = ['SNAPSHOT_STORE_PART=96u', 'SNAPSHOT_STORE_SETTING=2048u', 'WORLD_BYTES=2048'];

/** `parts`: the product's size of a setting, or small parts. */
export function buildModel(parts: 'product' | 'small' = 'product') {
  return buildCHarness({
    ...(parts === 'small' ? { defines: SMALL_PARTS } : {}),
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
