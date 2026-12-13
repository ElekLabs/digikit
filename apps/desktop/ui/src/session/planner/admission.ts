// The queue's admission rules, as decisions (the Queue table of docs/design/workspace-session.md): a command that arrives while another runs
// is refused with the reason, waits behind it, is dropped, or interrupts a boot. The queue's mechanics (one run, one `next` slot, the 30 s
// question) are in queue.ts.
import { dropped, wait, type Admit, type Refusal } from '../plan';
import {
  holdsEmulator,
  holdsTarget,
  holdsWorkspace,
  type Hold,
  type RunFacts,
  type SessionFacts,
} from '../session-state';
import type { CommandKind } from '../command';
import type { Admission } from './rule';

const waitFor = (label: string, holder?: string) => wait(`Wait for ${label} to finish`, holder);
const waitHold = (hold: Hold) => waitFor(hold.label, hold.label);

/** The run can be cancelled at once: a boot stops, and a run that only asks has had no effect and has nothing to lose. */
const preemptible = (run: RunFacts) => run.booting || run.asking;

/**
 * A command that waits for the holds of `scope` (`user`: any hold, as it uses the document and the emulator; the workspace classes: those of
 * the workspace): refused while another runs, except behind the autosave, where it waits.
 */
function userAdmit(
  facts: SessionFacts,
  run: RunFacts | undefined,
  next: CommandKind | undefined,
  scope: (hold: Hold) => boolean = () => true,
  sides: string[] = [],
): Admit | Refusal {
  if (run) return run.background && !next ? 'queue' : waitFor(run.label);
  if (sides.length) return waitFor(sides[0]!);
  const hold = facts.holds.find(scope);
  return hold ? waitHold(hold) : 'run';
}

/** The run replaces the open workspace and has not committed yet: what plans on the workspace waits for the new one. */
const replacing = (run: RunFacts | undefined) => !!run?.leaves && !run.booting;

/** Nothing runs: it runs. Something does: it runs beside it. A command of one target orders against no job of another target. */
const atOnce = (run: RunFacts | undefined, sides: string[]): Admit => (run || sides.length ? 'beside' : 'run');

/** A hold of the emulator that cannot be asked to stop: what keeps a leave from stopping the emulator now. */
const stuckHold = (facts: SessionFacts) => facts.holds.find((h) => holdsEmulator(h) && !h.cancellable);

/**
 * A leave stops the emulator, so an emulator job that can be stopped is stopped first (a boot is), and one that cannot is waited for, whatever
 * the run is: a run that can be pre-empted does not make a Reloading, Resetting or Closing emulator job go away. Side runs (a Save beside a boot)
 * are waited for by the interrupt, not refused.
 */
function leaveAdmit(
  facts: SessionFacts,
  run: RunFacts | undefined,
  next: CommandKind | undefined,
  sides: string[],
): Admit | Refusal {
  const stuck = stuckHold(facts);
  if (stuck) return waitHold(stuck);
  if (run) return preemptible(run) ? 'interrupt' : userAdmit(facts, run, next, holdsWorkspace);
  if (sides.length) return 'interrupt';
  const refused = userAdmit(facts, run, next, holdsWorkspace);
  if (typeof refused === 'object') return refused;
  return facts.holds.some((h) => h.blocks === 'emulator') ? 'interrupt' : 'run';
}

/** What a command of the class gets before the app's first workspace is open (the commands `starting` runs have their own entry). */
export function beforeFirst(admission: Admission): Refusal {
  return admission === 'autosave' || admission === 'event' || admission === 'device'
    ? dropped('The app is starting.')
    : wait('Wait for the workspace to open.');
}

/** How `kind` of the given class is taken in the facts' state, or why it is not. Not called while the app starts. */
export function admit(facts: SessionFacts, kind: CommandKind, admission: Admission): Admit | Refusal {
  const { state } = facts;
  if (state.kind === 'quitting') {
    if (kind === 'quit') return dropped('Already quitting.');
    if (admission === 'autosave' || admission === 'event' || admission === 'device')
      return dropped('The app is quitting.');
    return wait('The app is quitting.');
  }
  if (state.kind === 'starting') return beforeFirst(admission);
  const { run, next } = state;
  const sides = state.sides ?? [];
  const hold = facts.holds.find(holdsWorkspace);
  switch (admission) {
    case 'autosave':
      return run || hold || sides.length ? dropped('Something else is running. The timer asks again.') : 'run';
    case 'event':
      return run ? 'latest' : 'run';
    case 'edit':
      // a leave that has not committed yet replaces the workspace under the edit; from the commit on (the boot phase) the workspace is the new one
      return replacing(run) ? waitFor(run!.label) : 'beside';
    case 'quit':
      if (run?.command === 'quit' || next === 'quit') return dropped('Already quitting.');
      if (!run) return sides.length ? 'interrupt' : 'run';
      return preemptible(run) ? 'interrupt' : 'queue';
    // never refused: it pre-empts a run that can be cancelled, and otherwise takes the `next` slot, replacing what waits there
    case 'interrupt':
      if (run) return preemptible(run) ? 'interrupt' : 'queue';
      if (facts.holds.length) return facts.holds.every((h) => h.cancellable) ? 'interrupt' : 'queue';
      return sides.length ? 'interrupt' : 'run';
    case 'user':
      return userAdmit(facts, run, next, undefined, sides);
    // leaves the workspace: pre-empts a run that can be cancelled (a boot) and stops an emulator job; otherwise a user command
    case 'leave':
    // lets go of the card as a leave does (a boot is stopped, an emulator job that cannot stop is waited for), and replaces no workspace
    case 'release':
      return leaveAdmit(facts, run, next, sides);
    // the target commands: only what writes the same thing orders them. A boot, a save or a library job of another owner is no concern of theirs
    case 'view':
      return atOnce(run, sides);
    case 'target': {
      // two selections take turns (the app's switch refuses a second one), a leave that has not committed replaces the workspace they write, and a
      // job on the target (an upload) keeps it. A library job, an emulator job and a save of the document are no concern of a pick.
      if (replacing(run) || run?.command === kind) return waitFor(run!.label);
      const busy = facts.holds.find(holdsTarget);
      return busy ? waitHold(busy) : atOnce(run, sides);
    }
    case 'device':
      return replacing(run) || run?.command === kind ? 'latest' : atOnce(run, sides);
    // writes the document: a boot is no hold on the document (the capture leaves out the running state it cannot give), so it runs beside it
    case 'save': {
      // a side run is a job of the workspace of its own: a second Save joins it through the one Persister
      if (!run?.booting) return userAdmit(facts, run, next, holdsWorkspace);
      const held = userAdmit(facts, undefined, next, holdsWorkspace);
      return held === 'run' ? 'beside' : held;
    }
    // the emulator's own commands: a hold that leaves the emulator alone (a library job, a recording) does not refuse them
    case 'emulator': {
      if (run) return waitFor(run.label);
      if (sides.length) return waitFor(sides[0]!);
      const busy = facts.holds.find(holdsEmulator);
      return busy ? waitHold(busy) : 'run';
    }
  }
}
