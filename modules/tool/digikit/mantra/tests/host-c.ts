import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const here = import.meta.dirname;
const moduleDir = path.join(here, '..');
const root = path.join(moduleDir, '../../../..');

/** The C files patchkit generates for the module's generators (`patchkit-tools workbench-ts --write`): the wrappers and the table, which the host tests link like the build does. */
function generatedSources(): string[] {
  const gen = path.join(moduleDir, 'workbench/gen');
  return fs.readdirSync(gen).filter((name) => name.endsWith('.c')).map((name) => path.join(gen, name));
}

/** Builds `driver` (a file of tests/) with the module's own C: `sources` below src/c, and the generated generators when `withGenerators`. The include folders are the build's: the generators' shared header, the generated headers and the SDK. */
export function compileHost(binary: string, driver: string, sources: string[], withGenerators = true): void {
  execFileSync('cc', [
    '-std=c11', '-Wall', '-Wextra', '-Werror',
    `-I${path.join(moduleDir, 'generators')}`, `-I${path.join(moduleDir, 'workbench/gen')}`, `-I${path.join(root, 'sdk/include')}`,
    path.join(here, driver),
    ...sources.map((s) => path.join(moduleDir, 'src/c', s)),
    ...(withGenerators ? generatedSources() : []),
    '-o', binary,
  ]);
}
