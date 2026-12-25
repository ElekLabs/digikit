// The command of each step of a new module (new-module.ts).
import { delimiter, dirname } from 'node:path';
import type { NewModule, Step } from './new-module.ts';

export interface ModuleCommand {
  command: string;
  args: string[];
  env?: Record<string, string>;
  /** What a person types to run it again. */
  again: string;
}

const PATCHKIT = ['run', 'python', '-m', 'tools.patchkit.patchkit'];

/** `roots` is the PATCHKIT_MODULES of the caller. */
export function moduleCommand({ kind, id, folder }: NewModule, step: Step, roots = ''): ModuleCommand {
  if (kind === 'service') {
    const target = `core/services/${id}:build-objects`;
    return step === 'generate'
      ? { command: 'uv', args: [...PATCHKIT, 'gen'], again: 'patchkit gen' }
      : { command: 'node', args: ['tools/nx/nx.mjs', 'run', target], again: `pnpm nx:pilot run ${target}` };
  }
  // patchkit skips a root that is inside one of the repository's own, so the folder is named in every case
  const env = { PATCHKIT_MODULES: [dirname(folder.absolute), roots].filter(Boolean).join(delimiter) };
  return step === 'generate'
    ? { command: 'uv', args: [...PATCHKIT, 'gen', '--modules', id], env, again: `patchkit gen --modules ${id}` }
    : {
        command: 'uv',
        args: [...PATCHKIT, 'build', folder.absolute],
        env,
        again: `mise run module:build -- ${folder.absolute}`,
      };
}
