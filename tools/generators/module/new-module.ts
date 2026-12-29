// What follows the writing of a new module's files: which steps run, and what a failure leaves. The commands themselves are
// module-command.ts.
import { dirname } from 'node:path';
import type { ModuleFolder } from './module-folder.ts';
import type { ModuleKind } from './module-kind.ts';

export interface NewModule {
  kind: ModuleKind;
  /** The id as it was given: AUTHOR/NAME, or the name of a service. */
  id: string;
  folder: ModuleFolder;
  build: boolean;
}

export type Step = 'generate' | 'build';

/** Runs one step: nothing when it succeeded, else the command that runs it again. */
export type Perform = (step: Step) => string | undefined;

/** The steps of the module. patchkit finds a service only below services/, so one written elsewhere has none. */
export function stepsOf({ kind, folder, build }: NewModule): Step[] {
  if (kind === 'service' && !folder.inPlace) return [];
  return build ? ['generate', 'build'] : ['generate'];
}

function nextSteps({ kind, id, folder }: NewModule): string[] {
  if (kind === 'service')
    return folder.inPlace
      ? [
          `next: answer the questions of ${folder.shown}/README.md, then`,
          `      mise run module:check -- service/${id}`,
        ]
      : [`next: move ${folder.shown} to services/${id}: patchkit finds a service only there`];
  const where = folder.inPlace ? '' : `PATCHKIT_MODULES=${dirname(folder.absolute)} `;
  return [
    `next: ${where}mise run module:check -- ${id}`,
    `      ${where}mise run module:pack -- ${id} --device dt2`,
    `      ${where}mise run dk:run -- ${id} --emu --seconds 10    # needs \`mise run workbench\` running`,
  ];
}

/** Runs the steps and answers the lines that say what to do next. A failed step ends the run and leaves the files. */
export function finishModule(module: NewModule, perform: Perform): string[] {
  for (const step of stepsOf(module)) {
    const again = perform(step);
    if (again !== undefined)
      throw new Error(`${step} failed; ${module.folder.shown} is left in place: fix it, then run \`${again}\``);
  }
  return nextSteps(module);
}
