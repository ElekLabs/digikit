// The pure edits of the document and the recovery offer. An edit changes the document only: it runs beside any run that does not leave the
// workspace. The recovery commands read the working copy (an inquiry) and then edit.
import { validModuleId } from '@digi/workbench-core/host/module-id.ts';
import { ask, invalid, makePlan, type Step } from '../plan';
import { startSteps } from './boot';
import { hasEmulator } from './targets';
import type { RulesOf } from './rule';

/** The refusal of a DSP module that is not an ID like `author/name`. */
const BAD_MODULE = 'Use a lowercase module ID like author/name.';

/** The refusal of the restore choice in a workspace with no emulator section. */
const NO_EMULATOR = 'This workspace has no emulator.';

export const editRules = {
  rename: {
    admission: 'edit',
    applies: () => true,
    plan: ({ command }) =>
      makePlan('Renaming workspace', [{ kind: 'edit', edit: { edit: 'name', name: command.name } }], { job: false }),
  },
  // the restore choice is the emulator section's: without one the menu item is grey and says why
  setRestoreCheckpoint: {
    admission: 'edit',
    applies: () => true,
    plan: (ctx) =>
      hasEmulator(ctx)
        ? makePlan(
            'Saving restore choice',
            [{ kind: 'edit', edit: { edit: 'restoreCheckpoint', restore: ctx.command.restore } }],
            { job: false },
          )
        : invalid(NO_EMULATOR),
  },
  dspModule: {
    admission: 'edit',
    applies: () => true,
    plan: ({ command }) =>
      validModuleId(command.module)
        ? makePlan('Saving DSP', [{ kind: 'edit', edit: { edit: 'dspModule', module: command.module } }], {
            job: false,
          })
        : invalid(BAD_MODULE),
  },
  // a report folder is copied into the workspace folder first, and its name goes into the document
  dspReport: {
    admission: 'user',
    applies: () => true,
    plan: ({ command }) =>
      validModuleId(command.module)
        ? makePlan('Saving DSP', [
            { kind: 'copyDspReport', module: command.module, source: command.source },
            { kind: 'edit', edit: { edit: 'dspModule', module: command.module, report: true } },
            { kind: 'note', text: 'DSP report copied. Save to keep the selection.', announce: true },
          ])
        : invalid(BAD_MODULE),
  },
  // the recovery copy's document becomes the current one (a change to Save); a mounted card restarts on its card
  restoreRecovery: {
    admission: 'user',
    applies: ({ doc }) => doc.recoveryOffered,
    plan({ facts, answers }) {
      if (!answers.recovery) return ask({ ask: 'recovery' });
      const steps: Step[] = [
        { kind: 'edit', edit: { edit: 'document', document: answers.recovery } },
        // the recovery copy's document is the current one now: the offer is taken
        { kind: 'offerRecovery', offer: undefined },
      ];
      const path = answers.recovery.emulator?.firmware.path;
      if (facts.card === 'mounted' && path) steps.push({ kind: 'stop' }, ...startSteps(path));
      return makePlan('Restoring unsaved changes', steps);
    },
  },
  discardRecovery: {
    admission: 'user',
    applies: ({ doc }) => doc.recoveryOffered,
    plan: ({ doc }) =>
      makePlan('Discarding unsaved changes', [{ kind: 'discardWorking', id: doc.doc.id }], { job: false }),
  },
} satisfies RulesOf<
  'rename' | 'setRestoreCheckpoint' | 'dspModule' | 'dspReport' | 'restoreRecovery' | 'discardRecovery'
>;
