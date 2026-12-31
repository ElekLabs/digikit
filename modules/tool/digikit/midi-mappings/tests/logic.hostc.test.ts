import { buildCHarness } from '@digi/test-support/c-harness';
import { expect, test } from 'vitest';

const MODULE = 'modules/tool/digikit/midi-mappings';
const source = (name: string) => `${MODULE}/src/c/${name}.c`;
const TEXT = 'runtime/apps/ui-components/src/text.c';
const FAKE_FOCUS = 'sdk/tests/host/fake_focus.c';

/** The pure part of the list: texts, names and states, the order and the rows. */
const LIST = ['mapping_text', 'mapping_info', 'mapping_list', 'mapping_rows', 'grouped_rows', 'mapping_refusal', 'action_list'].map(source);

/** Builds a driver of this folder with the sources it names and runs it; a failed check of a driver aborts it. */
function run(driver: string, sources: readonly string[]) {
  const harness = buildCHarness({
    sources: [`${MODULE}/tests/${driver}`, ...sources, TEXT],
    includes: ['sdk/include', `${MODULE}/workbench/gen`],
    warnings: ['-Wall', '-Wextra', '-Werror', '-Wno-unknown-pragmas'],
  });
  expect(harness.run({ timeoutMs: 60_000 }).status).toBe(0);
}

test('the list: its order, rows, texts and states, and the reasons of a refusal', () => {
  run('rows-driver.c', [`${MODULE}/tests/fake_service.c`, ...LIST]);
}, 120_000);

test('the header of LEARN: the words for a state of the service, and for how long', () => {
  run('steps-driver.c', ['learn_steps', 'mapping_text', 'mapping_refusal', 'action_list'].map(source));
}, 120_000);

test('the page: cursor, menu, filter, delete and LEARN', () => {
  run('page-driver.c', [`${MODULE}/tests/fake_service.c`, FAKE_FOCUS, ...LIST, ...['mapping_page', 'action_picker', 'mapping_menu', 'group_filter', 'panel_cursor'].map(source)]);
}, 120_000);

test('the page as a view: LEARN takes the screen by one path, and FUNC keeps the menus', () => {
  const view = ['mappings_view', 'learn_view', 'menu_exit', 'learn_steps', 'mapping_page', 'action_picker', 'mapping_menu', 'group_filter', 'panel_cursor'];
  run('view-driver.c', [`${MODULE}/tests/fake_service.c`, FAKE_FOCUS, ...LIST, ...view.map(source)]);
}, 120_000);

test('the Workbench queries: the handlers over a fake service', () => {
  run('queries-driver.c', [`${MODULE}/tests/fake_service.c`, ...LIST, source('mapping_queries'), source('learn_queries'), source('query_names')]);
}, 120_000);
