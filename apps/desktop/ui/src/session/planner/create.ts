// A new workspace replacing the open one: New (after the dialog) and New from firmware (the command line, Choose File, Change Firmware on a
// running card). The new workspace is built first, as a staged step: when that fails the old one stays open and nothing of it was deleted.
import { type LeaveAction } from '../../workspace/workspace-decisions';
import { ask, cancelled, makePlan, wait, type CreateSpec, type Outcome, type Step } from '../plan';
import type { SessionFacts } from '../session-state';
import { fileName, startSteps } from './boot';
import { departure, stopSteps, type Departure, type LeaveRead } from './leave';
import type { RulesOf } from './rule';

/** A new unsaved workspace for the firmware at `path`: the app's defaults, the command line's card and runtime choice when given. */
export function unsavedSpec(
  facts: SessionFacts,
  input: { path: string; card?: string | undefined; runtime?: boolean | undefined },
): CreateSpec {
  return {
    kind: 'unsaved',
    firmware: input.path,
    ...(input.card && { card: input.card }),
    runtime: input.runtime ?? facts.defaults.runtime,
    dsp: facts.defaults.dsp,
    ...(!facts.defaults.restoreCheckpoint && { restoreCheckpoint: false as const }),
  };
}

/** Build, leave, stop, switch to the new workspace, then the steps that follow (`then`). The cleanup of the left workspace follows the switch. */
function replacing(label: string, facts: SessionFacts, left: Departure, spec: CreateSpec, then: Step[]): Outcome {
  return makePlan(
    label,
    [
      { kind: 'create', spec, text: 'Building card…' },
      ...left.before,
      ...stopSteps(facts, 'Closing the previous workspace…'),
      { kind: 'setDocument', take: 'create' },
      ...left.after,
      ...then,
    ],
    { leaves: true, commit: 'setDocument' },
  );
}

/** A new unsaved workspace of a firmware, in place of the open one (`action`: how the leave asks). */
export function replaceWithFirmware(
  read: LeaveRead,
  action: LeaveAction,
  input: { path: string; card?: string; runtime?: boolean; name?: string },
): Outcome {
  const left = departure(read, action, `Opening ${fileName(input.path)}`);
  if (left.kind !== 'departure') return left;
  return replacing(`Opening ${fileName(input.path)}`, read.facts, left, unsavedSpec(read.facts, input), [
    ...(input.name !== undefined
      ? ([{ kind: 'edit', edit: { edit: 'name', name: input.name } }] satisfies Step[])
      : []),
    ...startSteps(input.path),
  ]);
}

export const createRules = {
  // the dialog comes first and nothing has an effect until Create: the questions, then the plan
  new: {
    admission: 'leave',
    applies: () => true,
    plan(ctx) {
      const { answers, facts } = ctx;
      const draft = answers.draft;
      if (draft === undefined) return ask({ ask: 'draft' });
      if (draft === null) return cancelled();
      if (draft.saveTo === 'folder' && answers.destination === undefined) {
        return ask({ ask: 'destination', purpose: 'save', name: draft.name });
      }
      if (answers.destination === null) return cancelled();
      const destination = draft.saveTo === 'folder' ? answers.destination : undefined;
      if (draft.kind === 'hardware' && answers.device === undefined) return ask({ ask: 'device', port: draft.port });
      if (draft.kind === 'hardware' && !answers.device) return wait(`No device answered on ${draft.port}.`);
      const left = departure(ctx, 'open');
      if (left.kind !== 'departure') return left;
      const rename: Step[] = [{ kind: 'edit', edit: { edit: 'name', name: draft.name } }];
      if (draft.kind === 'hardware') {
        const model = answers.device?.model ?? '';
        if (destination !== undefined) {
          const spec = { kind: 'hardware', destination, name: draft.name, model, port: draft.port } as const;
          return replacing('Creating hardware workspace', facts, left, spec, [
            { kind: 'note', text: 'Saved.', announce: true },
          ]);
        }
        const spec = { kind: 'unsavedHardware', model, port: draft.port } as const;
        return replacing('Creating hardware workspace', facts, left, spec, [
          ...rename,
          { kind: 'note', text: 'Workspace created.', announce: true },
        ]);
      }
      if (destination !== undefined) {
        const spec: CreateSpec = {
          kind: 'folder',
          destination,
          name: draft.name,
          firmware: draft.firmware,
          runtime: facts.defaults.runtime,
          dsp: facts.defaults.dsp,
          ...(!facts.defaults.restoreCheckpoint && { restoreCheckpoint: false as const }),
        };
        return replacing('Creating workspace', facts, left, spec, [
          ...startSteps(draft.firmware),
          { kind: 'note', text: 'Saved.', announce: true },
        ]);
      }
      return replacing(
        `Opening ${fileName(draft.firmware)}`,
        facts,
        left,
        unsavedSpec(facts, { path: draft.firmware }),
        [...rename, ...startSteps(draft.firmware)],
      );
    },
  },
  newFromFirmware: {
    admission: 'interrupt',
    applies: () => true,
    plan: (ctx) => replaceWithFirmware(ctx, 'replace', ctx.command),
  },
} satisfies RulesOf<'new' | 'newFromFirmware'>;
