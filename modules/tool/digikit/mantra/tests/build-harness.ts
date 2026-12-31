import fs from 'node:fs';
import path from 'node:path';
// A relative path: the device tests import this file, and their config has no alias for the helper.
import { buildCHarness, type CHarness, type CHarnessOptions } from '../../../../../packages/test-support/src/c-harness.ts';

export const MODULE = 'modules/tool/digikit/mantra';

/** The package's text and path helpers (`dk_text_*`, `dk_path_*`): the same C as on the device. */
export const TEXT_SOURCE = 'runtime/apps/ui-components/src/text.c';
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
  /** False when the driver has its own generator table. */
  generators?: boolean;
  sources?: string[];
  /** The host library of script_vm/, for a driver that reads real scripts. */
  scriptVm?: string;
  options?: Omit<CHarnessOptions, 'sources'>;
}

/** Builds a driver with the module's C, the generators that patchkit writes, and the include folders of the build. */
export function buildMantra({ driver, folders, except = [], generators = true, sources = [], scriptVm, options = {} }: MantraHarness): CHarness {
  const left = new Set(except.map((file) => `${MODULE}/src/c/${file}`));
  return buildCHarness({
    ...options,
    sources: [
      `${MODULE}/tests/${driver}`,
      ...folders.flatMap((folder) => cFiles(path.posix.join(MODULE, 'src/c', folder))).filter((file) => !left.has(file)),
      ...(generators ? cFiles(`${MODULE}/workbench/gen`) : []),
      // The saved scripts are part of the generators: a fake card, and the Rust reader or none.
      ...(folders.includes('generator') ? [`${MODULE}/tests/fakes/fake-card.c`, scriptVm ?? `${MODULE}/tests/fakes/no-describe.c`, PATH_SOURCE, TEXT_SOURCE] : []),
      // The generators can bring the text helpers already.
      ...sources.filter((file) => !(folders.includes('generator') && file === TEXT_SOURCE)),
    ],
    includes: [`${MODULE}/generators`, `${MODULE}/workbench/gen`, `${MODULE}/src/c`, `${MODULE}/tests`, `${MODULE}/tests/fakes`, 'sdk/include', ...(options.includes ?? [])],
  });
}
