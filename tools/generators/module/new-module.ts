// What happens after the files of a new module are written: `patchkit gen`, the build and the next steps. The commands are run by a
// `Run` passed in. A failure leaves the files and says how to go on.
import { delimiter, dirname } from 'node:path';
import type { ModuleFolder } from './module-folder.ts';
import type { ModuleKind } from './module-kind.ts';

/** One command of the repository; true when it succeeded. Its output goes to the caller. */
export type Run = (command: string, args: string[], env?: Record<string, string>) => boolean;

export interface NewModule {
  kind: ModuleKind;
  /** The id as it was given: AUTHOR/NAME, or the name of a service. */
  id: string;
  folder: ModuleFolder;
  build: boolean;
}

const PATCHKIT = ['run', 'python', '-m', 'tools.patchkit.patchkit'];

function failed(what: string, folder: ModuleFolder, then: string): Error {
  return new Error(`${what} failed; ${folder.shown} is left in place: fix it, then run \`${then}\``);
}

/** The next steps of a new service, after `patchkit gen` and its build. */
function finishService({ id, folder, build }: NewModule, run: Run): string[] {
  if (!folder.inPlace) return [`next: move ${folder.shown} to services/${id}: patchkit finds a service only there`];
  if (!run('uv', [...PATCHKIT, 'gen'])) throw failed('patchkit gen', folder, 'patchkit gen');
  const target = `core/services/${id}:build-objects`;
  if (build && !run('node', ['tools/nx/nx.mjs', 'run', target]))
    throw failed('build', folder, `pnpm nx:pilot run ${target}`);
  return [
    `next: answer the questions of ${folder.shown}/README.md, then`,
    `      mise run module:check -- service/${id}`,
  ];
}

/** The next steps of a new content module, after `patchkit gen` and its build. */
function finishContent({ id, folder, build }: NewModule, run: Run, roots: string): string[] {
  // patchkit skips a root that is inside one of the repository's own, so the folder is named in every case
  const env = { PATCHKIT_MODULES: [dirname(folder.absolute), roots].filter(Boolean).join(delimiter) };
  if (!run('uv', [...PATCHKIT, 'gen', '--modules', id], env))
    throw failed('patchkit gen', folder, `patchkit gen --modules ${id}`);
  if (build && !run('uv', [...PATCHKIT, 'build', folder.absolute], env))
    throw failed('build', folder, `mise run module:build -- ${folder.absolute}`);
  const where = folder.inPlace ? '' : `PATCHKIT_MODULES=${dirname(folder.absolute)} `;
  return [
    `next: ${where}mise run module:check -- ${id}`,
    `      ${where}mise run module:pack -- ${id} --device dt2`,
    `      ${where}mise run dk:run -- ${id} --emu --seconds 10    # needs \`mise run workbench\` running`,
  ];
}

export function finishModule(module: NewModule, run: Run, roots = ''): string[] {
  return module.kind === 'service' ? finishService(module, run) : finishContent(module, run, roots);
}
