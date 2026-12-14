// Save, Save As, the autosave and the checkpoint after a cold boot. A Save of a saved workspace is one persist; the unsaved slot has no folder, so its Save asks where, as Save As
// does. The autosave writes the slot to its folder and a saved workspace to its working folder (its recovery copy), and only when something is
// worth writing. The checkpoint writes where the card and the document are as saved (the folder), else as the autosave does.
import { persistLabel, type PersistRequest } from '../../workspace/workspace-persister';
import { ask, cancelled, dropped, makePlan, wait, type Outcome, type Step } from '../plan';
import { bootedNote, captureNow } from './capture';
import type { WorkspaceCapture } from '@digi/workbench-core/host/workspace.ts';
import { persistStep } from './persist-step';
import type { Ctx, RulesOf } from './rule';

/** Save As: ask where, write the workspace there as a new folder, and make the copy the open workspace. The folder the user chose names it (the dialog proposes a name). */
function saveAs({ doc, facts, answers }: Pick<Ctx<'save'>, 'doc' | 'facts' | 'answers'>): Outcome {
  if (answers.destination === undefined) {
    const proposed = doc.slot ? doc.doc.name : `${doc.doc.name} Copy`;
    return ask({ ask: 'destination', purpose: 'save', name: proposed, for: doc.doc.id });
  }
  if (answers.destination === null) return cancelled();
  // the answer belongs to the workspace the question was asked for: a leave that committed meanwhile made this another one, and nothing is written
  if (answers.destinationFor !== doc.doc.id) return wait('The workspace changed. Save As again.');
  const steps: Step[] = [
    { kind: 'saveAs', destination: answers.destination, capture: captureNow(facts) },
    { kind: 'adoptLayout', from: doc.doc.id },
    { kind: 'setDocument', take: 'saveAs' },
    // the edits live in the copy now: the original's recovery copy has nothing the user wants back
    ...(doc.slot ? [] : ([{ kind: 'discardWorking', id: doc.doc.id }] satisfies Step[])),
    {
      kind: 'note',
      text: facts.card === 'mounted' ? 'Saved. The card now saves to this copy.' : 'Saved.',
      announce: true,
    },
    ...bootedNote(facts),
  ];
  return makePlan('Saving workspace', steps, { commit: 'setDocument' });
}

/**
 * A write nobody asked for, in the background, to `target` (the recovery copy when it is the working folder). `digest`: what the card has that
 * the last write does not (none: that write is the card).
 */
function backgroundWrite(
  target: PersistRequest['target'],
  capture: WorkspaceCapture,
  digest: string | undefined,
): Outcome {
  const request: PersistRequest = { target, capture, quiet: true, background: true };
  return makePlan(persistLabel(request), [persistStep(request, target === 'working' ? { copy: { digest } } : {})], {
    background: true,
  });
}

export const saveRules = {
  save: {
    admission: 'save',
    applies: () => true,
    plan(ctx) {
      if (ctx.doc.slot) return saveAs(ctx);
      // the document whatever the target, with the card when one is mounted and idle (and its running state while the emulator runs)
      const request: PersistRequest = {
        target: 'folder',
        capture: captureNow(ctx.facts),
        quiet: false,
        background: false,
      };
      return makePlan(
        persistLabel(request),
        [
          persistStep(request),
          // the folder has all there is: the recovery copy goes unless an edit made while saving is newer
          { kind: 'discardWorking', id: ctx.doc.doc.id, whenClean: true },
          ...bootedNote(ctx.facts),
        ],
        { commit: 'persist' },
      );
    },
  },
  saveAs: { admission: 'save', applies: () => true, plan: saveAs },
  autosave: {
    admission: 'autosave',
    applies: () => true,
    plan({ command, facts, doc, answers }) {
      // what a Save or a slot write just made of the document (the machine's fields) is not an edit
      if (command.why === 'edit' && !doc.edited) return dropped('Nothing to write.');
      const capture = captureNow(facts, 'overlay');
      if (capture !== 'none' && answers.cardChange === undefined) return ask({ ask: 'cardChange' });
      const digest = answers.cardChange ?? undefined;
      if (!doc.edited && !digest) return dropped('Nothing to write.');
      // the working copy has this document and this card already
      if (!doc.slot && doc.copied && doc.copied.digest === digest) return dropped('The recovery copy is current.');
      return backgroundWrite(doc.slot ? 'folder' : 'working', capture, digest);
    },
  },
  // a cold boot finished: the running card is written with no user action (the target raises it as an event). The checkpoint is machine state,
  // never the user's work: where the saved folder has all of the document and the card but the running state it goes there (a plain open
  // resumes from it), else to where the autosave writes
  checkpoint: {
    admission: 'checkpoint',
    applies: ({ facts }) => facts.targets.emulator.declared,
    plan({ facts, doc, answers }) {
      // no capture while the card boots or reloads (the same rule as every write), and none of a state the emulator cannot give
      if (captureNow(facts) !== 'snapshot') return dropped('The running state cannot be written now.');
      if (doc.slot) return backgroundWrite('folder', 'snapshot', undefined);
      if (answers.cardChange === undefined) return ask({ ask: 'cardChange' });
      const digest = answers.cardChange ?? undefined;
      // the document and the card are the saved ones: the folder takes the running state; any other work waits in the recovery copy for a Save
      return backgroundWrite(!doc.newer && !digest ? 'folder' : 'working', 'snapshot', digest);
    },
  },
} satisfies RulesOf<'save' | 'saveAs' | 'autosave' | 'checkpoint'>;
