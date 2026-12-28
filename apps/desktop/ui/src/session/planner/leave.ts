// Leaving the open workspace (Open, Close, Quit, and the replace of New from firmware): the question, and the steps a leave takes. The rules are
// the existing pure ones (`closePrompt`, `closeAsks` in workspace-decisions.ts); this turns the answer into steps. Save leaves only by the
// persist step succeeding, so a failed save leaves the workspace open: no step after it runs. The plan commits at the step that makes the
// transition (`setDocument`, or `hostQuit`): what `after` holds (the deletion of the working folder) runs only once it has.
import { closeQuestion, type CloseQuestion } from '@digi/workbench-core/jobs/close-guard.ts';
import { isEmpty } from '@digi/workbench-core/host/workspace.ts';
import { closePrompt, type LeaveAction } from '../../workspace/workspace-decisions';
import { ask, cancelled, makePlan, type Inquiry, type Refusal, type Step, type Answers } from '../plan';
import type { DocumentFacts, SessionFacts } from '../session-state';
import { captureNow } from './capture';
import { persistStep } from './persist-step';
import { recoverySteps } from './recovery';
import { ownTarget } from './target';
import type { RulesOf } from './rule';

export const REPLACE_WORKSPACE = 'Replace this workspace? Unsaved card changes are lost.';

/** What the planner reads to decide a leave. */
export interface LeaveRead {
  facts: SessionFacts;
  doc: DocumentFacts;
  answers: Answers;
}

/** The steps of a leave: `before` them the workspace is as it was; `after` them the working folder it leaves is deleted when asked. */
export interface Departure {
  kind: 'departure';
  before: Step[];
  after: Step[];
}

/** The unsaved slot holds something to lose: a target, or an edit since it was opened. */
const slotHolds = (doc: DocumentFacts) => !isEmpty(doc.doc) || doc.openedEdited;

const inquiry = (question: CloseQuestion, warned: string | undefined): Inquiry =>
  question.kind === 'confirm'
    ? ask({ ask: 'confirm', message: question.message, action: question.quit, stay: question.stay, warned })
    : ask({
        ask: 'leave',
        message: question.message,
        save: question.save,
        discard: question.discard,
        stay: question.stay,
        warned,
      });

/** The emulator stops when its target has a card that runs or starts (a start that is interrupted lets go of what it began). */
export const stopSteps = (facts: SessionFacts, text?: string): Step[] =>
  facts.targets.emulator.active ? [{ kind: 'stop', ...(text && { text }) }] : [];

/**
 * The question of leaving, and what the answer makes of the leave. The unsaved slot is written when it is left for another workspace or by
 * a quit (with its running state), so only a Close of it asks, and only when it holds something; a new firmware replacing it asks only when
 * its card changed, and writes nothing. Any other workspace asks when its card is mounted or its document has changes. A quit asks the same
 * one question about a running job that warns (`closeQuestion`), and asks again when that warning changed while the user decided.
 */
export function departure(read: LeaveRead, action: LeaveAction, label?: string): Inquiry | Refusal | Departure {
  const { facts, doc, answers } = read;
  const mounted = facts.card === 'mounted';
  const none: Departure = { kind: 'departure', before: [], after: [] };
  if (doc.slot && mounted && action === 'replace') {
    if (answers.cardChange === undefined) {
      // the read is the first step of the command's job: the status bar shows it from the first moment
      return ask({ ask: 'cardChange', ...(label && { job: { label, text: 'Checking the current workspace…' } }) });
    }
    if (answers.cardChange === null) return none;
    if (answers.confirm === undefined)
      return ask({ ask: 'confirm', message: REPLACE_WORKSPACE, action: 'Replace Workspace' });
    return answers.confirm ? none : cancelled();
  }
  const prompt = closePrompt(
    { mounted, slot: doc.slot, changed: doc.edited, holds: slotHolds(doc), name: doc.doc.name },
    action,
  );
  const warning = action === 'quit' ? facts.closeWarning : undefined;
  // an answer that stays holds also when what was asked about has ended since
  if (answers.leave === 'cancel' || (action === 'quit' && answers.confirm === false)) return cancelled();
  const question = closeQuestion(warning, prompt);
  if (question) {
    const answered = question.kind === 'confirm' ? answers.confirm !== undefined : !!answers.leave;
    if (!answered || (warning && answers.warned !== warning.message)) return inquiry(question, warning?.message);
  }
  const before: Step[] = [];
  const after: Step[] = [];
  let copied = false;
  if (prompt) {
    if (answers.leave === 'discard') after.push({ kind: 'discardWorking', id: doc.doc.id });
    else if (doc.slot) {
      // the unsaved slot has no folder to save to: Save asks where, as Save As does
      if (answers.destination === undefined) return ask({ ask: 'destination', purpose: 'save', name: doc.doc.name });
      if (answers.destination === null) return cancelled();
      before.push({ kind: 'saveAs', destination: answers.destination, capture: captureNow(facts) });
      copied = true;
    } else {
      before.push(persistStep({ target: 'folder', capture: captureNow(facts), quiet: false, background: false }));
      // the folder has all there is, and the workspace is left: its recovery copy goes with it
      after.push({ kind: 'discardWorking', id: doc.doc.id });
    }
  }
  // the slot is kept where it is when the app goes on to another workspace or quits; a Close resets it and a new firmware replaces it
  if (doc.slot && (action === 'open' || action === 'quit') && !copied && (mounted || doc.edited)) {
    before.push(persistStep({ target: 'folder', capture: captureNow(facts), quiet: true, background: false }));
  }
  // last before the app goes: a step that fails before this leaves the running job as it was
  if (warning?.stop) before.push({ kind: 'stopWork', warned: warning.message });
  return { kind: 'departure', before, after };
}

export const leaveRules = {
  open: {
    admission: 'leave',
    applies: () => true,
    plan(ctx) {
      const { command, answers, facts } = ctx;
      const path = command.root ?? answers.path;
      if (path === undefined) return ask({ ask: 'path' });
      if (path === null) return cancelled();
      const opened = answers.opened;
      if (!opened) return ask({ ask: 'folder', path });
      const left = departure(ctx, 'open');
      if (left.kind !== 'departure') return left;
      return makePlan(
        'Opening workspace',
        [
          ...left.before,
          ...stopSteps(facts),
          { kind: 'setDocument', workspace: opened },
          ...recoverySteps(facts, opened),
          ...ownTarget(opened.document),
          ...left.after,
        ],
        { leaves: true, commit: 'setDocument' },
      );
    },
  },
  close: {
    admission: 'leave',
    applies: () => true,
    plan(ctx) {
      const { doc, facts } = ctx;
      const left = departure(ctx, 'close');
      if (left.kind !== 'departure') return left;
      return makePlan(
        'Closing workspace',
        [
          ...left.before,
          ...stopSteps(facts),
          // the slot is reset to an empty one; any other workspace gives way to the slot
          doc.slot ? { kind: 'resetSlot' } : { kind: 'openSlot' },
          { kind: 'setDocument', take: doc.slot ? 'resetSlot' : 'openSlot' },
          ...left.after,
        ],
        { leaves: true, commit: 'setDocument' },
      );
    },
  },
  quit: {
    admission: 'quit',
    applies: () => true,
    plan(ctx) {
      const left = departure(ctx, 'quit');
      if (left.kind !== 'departure') return left;
      // a mounted card that cannot be read now (it boots, or another owner holds the emulator) is in nothing the steps before keep: the
      // host keeps it. Don't Save keeps nothing.
      const unread = ctx.facts.card === 'mounted' && captureNow(ctx.facts) === 'none';
      const hostKeeps = unread && ctx.answers.leave !== 'discard';
      const quit: Step = { kind: 'hostQuit', ...(hostKeeps && { hostKeeps }) };
      // the app is going away only when everything before it worked: a failed or cancelled leave stays open
      return makePlan('Quitting', [...left.before, quit, ...left.after], {
        leaves: true,
        job: false,
        commit: 'hostQuit',
      });
    },
  },
} satisfies RulesOf<'open' | 'close' | 'quit'>;
