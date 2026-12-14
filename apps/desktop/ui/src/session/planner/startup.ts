// The app's start, before its first workspace is open. `starting` admits Startup (`startupPlan` decides which workspace opens), Open, New and
// Quit, and the firmware commands (Change Firmware, Choose file: a firmware chosen opens a workspace). Open and New run against nothing open (`NOTHING_OPEN`), so a failed Startup
// leaves a way out. Every other command waits for the first workspace ("Wait for the workspace to open."), or is hidden when it needs a
// section that nothing open can have. The app always has a workspace open after this.
import { emulatorOf } from '@digi/workbench-core/host/workspace.ts';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { DocumentFacts } from '../session-state';
import type { NativeFacts } from '../target/target';
import { startupPlan } from '../../startup/startup-plan';
import { ask, cancelled, makePlan, type Outcome, type Step } from '../plan';
import type { Answers } from '../plan';
import type { Command, CommandKind } from '../command';
import type { SessionFacts } from '../session-state';
import type { Admission } from './rule';
import { fileName, startSteps } from './boot';
import { replaceWithFirmware, unsavedSpec } from './create';
import { recoverySteps } from './recovery';
import { ownTarget } from './target';

/** Nothing is open: a clean document with no sections and nothing to lose, so the leave steps of the opening commands come out empty. */
export const NOTHING_OPEN: DocumentFacts = {
  doc: { schema: 'dk.workspace/3', id: '', name: '' },
  slot: false,
  edited: false,
  newer: false,
  openedEdited: false,
  recoveryOffered: false,
};

/** The commands `starting` runs with a plan of their own, and how the queue admits each. */
export const STARTING: Partial<Record<CommandKind, Admission>> = {
  startup: 'user',
  quit: 'quit',
  changeFirmware: 'interrupt',
};

/** Open, New and a firmware picked (Choose file) also run before the first workspace, as their rules say, against nothing open. The one list of them. */
export const OPENS_FIRST: ReadonlySet<CommandKind> = new Set<CommandKind>(['open', 'new', 'newFromFirmware']);

/** The emulator runs the card this workspace mounted: the same document and the same base image, and no boot is under way. */
function mountsCardOf(native: NativeFacts, document: WorkspaceDocument): boolean {
  return (
    !native.booting && native.card?.workspace === document.id && native.card.base === document.emulator?.card.baseSha256
  );
}

/** What the command does while nothing is open, or nothing when it is not one of the commands above. */
export function starting(facts: SessionFacts, command: Command, answers: Answers): Outcome | undefined {
  if (command.kind === 'quit')
    return makePlan('Quitting', [{ kind: 'hostQuit' }], { leaves: true, job: false, commit: 'hostQuit' });
  if (command.kind === 'changeFirmware') {
    if (answers.firmware === undefined) return ask({ ask: 'firmware', start: facts.appFirmware });
    if (answers.firmware === null) return cancelled();
    return replaceWithFirmware({ facts, doc: NOTHING_OPEN, answers }, 'replace', { path: answers.firmware });
  }
  if (command.kind !== 'startup') return undefined;
  const { launch } = command;
  // a boot the previous page started is still running: the controller refuses another load until it ends, so the run waits for it first
  const { native } = facts.targets.emulator;
  if (native.booting && !answers.native)
    return ask({
      ask: 'native',
      job: { label: 'Waiting for the emulator', text: 'Waiting for the boot that is running…', cancel: true },
    });
  // an emulator the launcher loaded runs no workspace's card: the last workspace opens, boots nothing, and takes the emulator as its own
  const { loaded } = launch;
  const adopt: Step[] = loaded ? [{ kind: 'adopt' }] : [];
  const file = loaded ? null : launch.syx;
  if (!file && answers.last === undefined) return ask({ ask: 'last' });
  const plan = startupPlan(
    { ...launch, syx: file },
    { loadOnStart: !loaded && command.loadOnStart },
    file ? undefined : (answers.last ?? undefined),
  );
  switch (plan.kind) {
    case 'new-unsaved':
      return makePlan(
        `Opening ${fileName(plan.firmware)}`,
        [
          {
            kind: 'create',
            spec: unsavedSpec(facts, { path: plan.firmware, card: plan.card, runtime: plan.runtime }),
            text: 'Building card…',
          },
          { kind: 'setDocument', take: 'create' },
          ...startSteps(plan.firmware),
        ],
        { leaves: true, commit: 'setDocument' },
      );
    case 'open-slot':
      return makePlan(
        'Opening workspace',
        [{ kind: 'openSlot' }, { kind: 'setDocument', take: 'openSlot' }, ...adopt],
        { leaves: true, commit: 'setDocument' },
      );
    case 'open': {
      // a workspace with no emulator section (an empty one) opens without a start
      const document = plan.workspace.document;
      // the card that runs is this workspace's (the same document and base image): the workspace takes it over, whatever the boot setting says
      const owned = mountsCardOf(native, document);
      const boot: Step[] =
        plan.boot && document.emulator && !owned ? startSteps(emulatorOf(document).firmware.path) : [];
      return makePlan(
        'Starting emulator',
        [
          { kind: 'setDocument', workspace: plan.workspace },
          ...recoverySteps(facts, plan.workspace),
          ...(boot.length ? boot : [...(owned ? [{ kind: 'adopt' } as const] : adopt), ...ownTarget(document)]),
        ],
        { leaves: true, commit: 'setDocument' },
      );
    }
    case 'select-device':
      return makePlan(
        'Opening workspace',
        [
          { kind: 'setDocument', workspace: plan.workspace },
          ...recoverySteps(facts, plan.workspace),
          ...adopt,
          { kind: 'selectTarget', target: plan.target },
        ],
        { leaves: true, commit: 'setDocument' },
      );
  }
}
