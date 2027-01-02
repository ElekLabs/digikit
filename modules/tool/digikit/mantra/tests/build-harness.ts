import fs from 'node:fs';
import path from 'node:path';
// A relative path: the device tests import this file, and their config has no alias for the helper.
import { buildCHarness, type CHarness, type CHarnessOptions } from '../../../../../packages/test-support/src/c-harness.ts';

export const MODULE = 'modules/tool/digikit/mantra';

/** The text and path helpers (`dk_text_*`, `dk_path_*`): the same C as on the device, the package's and the module's linked ones. */
export const TEXT_SOURCES = ['runtime/apps/ui-components/src/text.c', 'sdk/src/core/text.c'];
const PATH_SOURCE = 'runtime/apps/ui-components/src/path.c';

const root = path.join(import.meta.dirname, '../../../../..');

/** The module entry needs the module loader, so no test links it. */
const ENTRY = 'mantra_module.c';

function cFiles(folder: string): string[] {
  return fs
    .readdirSync(path.join(root, folder))
    .filter((name) => name.endsWith('.c') && name !== ENTRY)
    .map((name) => `${folder}/${name}`);
}

export interface MantraHarness {
  /** A driver in tests/. */
  driver: string;
  /** The folders of src/c to link; '' is src/c itself. */
  folders: string[];
  /** Files of those folders (relative to src/c) that the driver cannot link. */
  except?: string[];
  /** True when the driver has its own fake scripts. */
  ownScripts?: boolean;
  sources?: string[];
  /** The host library of script_vm/, for a driver with the real shipped scripts. Else the scripts are fakes. */
  scriptVm?: string;
  options?: Omit<CHarnessOptions, 'sources'>;
}

/** Builds a driver with the module's C and the include folders of the build. */
export function buildMantra({ driver, folders, except = [], ownScripts = false, sources = [], scriptVm, options = {} }: MantraHarness): CHarness {
  const fakes = `${MODULE}/tests/fakes`;
  const real = scriptVm ? [scriptVm] : [`${fakes}/fake-describe.c`, ...(ownScripts ? [] : [`${fakes}/fake-scripts.c`])];
  const left = new Set([...except, ...(scriptVm ? [] : ['generator/shipped_scripts.c'])].map((file) => `${MODULE}/src/c/${file}`));
  return buildCHarness({
    ...options,
    sources: [
      `${MODULE}/tests/${driver}`,
      ...folders.flatMap((folder) => cFiles(path.posix.join(MODULE, 'src/c', folder))).filter((file) => !left.has(file)),
      // The script store reads saved scripts: a fake card. Real or fake scripts.
      ...(folders.includes('generator') ? [`${fakes}/fake-card.c`, ...real, PATH_SOURCE, ...TEXT_SOURCES] : []),
      // The generator folder brings the text helpers already.
      ...sources.filter((file) => !(folders.includes('generator') && TEXT_SOURCES.includes(file))),
    ],
    includes: [`${MODULE}/workbench/gen`, `${MODULE}/src/c`, `${MODULE}/tests`, `${MODULE}/tests/fakes`, 'sdk/include', ...(options.includes ?? [])],
  });
}
