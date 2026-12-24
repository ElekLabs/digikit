import fs from 'node:fs';
import path from 'node:path';

/** What the module's C host tests that use `buildCHarness` share: the module's folder from the repository root, the include folders of the build, and the C files patchkit writes for the generators. */
export const MODULE = 'modules/tool/digikit/mantra';
export const HOST_INCLUDES = [`${MODULE}/generators`, `${MODULE}/workbench/gen`, `${MODULE}/tests/stubs`, 'sdk/include'];

/** The drawing of the components the system package serves to the page (runtime/apps/ui-components): a host test of a page compiles the same C the device draws with. */
/** The text helpers the package serves (`dk_text_*`): a host test compiles the same C. */
export const TEXT_SOURCE = 'runtime/apps/ui-components/src/text.c';
export const COMPONENT_SOURCES = ['param_row', 'title_bar', 'page_dots', 'sub_canvas', 'text'].map((n) => `runtime/apps/ui-components/src/${n}.c`);

const root = path.join(import.meta.dirname, '../../../../..');

export function generatorSources(): string[] {
  const gen = path.join(root, MODULE, 'workbench/gen');
  return fs.readdirSync(gen).filter((name) => name.endsWith('.c')).map((name) => `${MODULE}/workbench/gen/${name}`);
}
