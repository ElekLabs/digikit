// The queue's admission, as one rule over resources (the Queue section of docs/design/workspace-session.md). A command belongs to an admission class,
// and the class declares what it needs (`Claims`) and what it does when it meets what holds that: waits, interrupts, is kept as the latest, is
// dropped. The holders are every run in flight (the main run and the runs beside it) and what other owners hold. A command that meets none runs,
// beside whatever runs. The queue's mechanics (one run, one `next` slot, the 30 s question, ordering behind runs) are in queue.ts.
import { dropped, wait, type Admit, type Refusal } from '../plan';
import { claims, clash, EMULATOR, EVERYTHING, sameClaims, takes, type Claims } from '../resources';
import type { Hold, RunFacts, SessionFacts } from '../session-state';
import type { CommandKind } from '../command';
import type { Admission } from './rule';

/** What a command of the class does when it meets a holder of what it needs. */
type How =
  /** Refused with the reason, or behind the autosave in the one slot. */
  | 'wait'
  /** Like `wait`, except behind a run of its own claims that is no background write: it runs beside it and joins its write (the Persister). */
  | 'join'
  /** Stops what can be stopped (a boot, a job that can be cancelled) and waits for the runs beside; a holder that cannot be stopped is waited for. */
  | 'stop'
  /** Like `stop`, and takes the slot behind a run that cannot be stopped instead of being refused; nothing but a run or a job of its own holds it. */
  | 'interrupt'
  /** Runs after the runs that hold what it needs, in the order it arrived; refused behind another owner's job. */
  | 'order'
  /** Kept as the latest of its kind until the runs that hold what it needs end. */
  | 'latest'
  /** Dropped: the timer asks again. */
  | 'drop';

interface Class {
  claims: Claims;
  how: How;
  /** What other owners hold counts: a job of the library, the emulator or a target. Pure edits, events and Quit are held by none. */
  foreign: boolean;
  /** A second command of the same kind, while one runs or waits, is dropped with this reason. */
  once?: string;
  /** Dropped, with the same reason, whenever a run of the session, a run beside it or a job of another owner is in flight: it writes only when idle. */
  idle?: boolean;
}

const BUSY = 'Something else is running. The timer asks again.';
const WORKSPACE = ['document'] as const;

/** The claims of Reload, Cold Boot and Rebuild: the emulator's life and its card. */
const EMULATOR_CLAIMS = claims(['card', EMULATOR], WORKSPACE);
/** The claims of a write of the document and the card: it also reads the app's selection, which a pick writes (the document's target field). */
const WRITE = claims(['card', 'library', 'selection'], WORKSPACE);

const CLASSES: Record<Admission, Class> = {
  // the workspace's own commands: its card, the library and the emulator it starts
  user: { claims: claims(['card', 'library', EMULATOR], WORKSPACE), how: 'wait', foreign: true },
  emulator: { claims: EMULATOR_CLAIMS, how: 'wait', foreign: true },
  // a Save runs beside a boot: the boot holds the emulator's life and nothing else
  save: { claims: WRITE, how: 'join', foreign: true },
  // reads the document alone, so only a leave that has not committed holds it back
  edit: { claims: claims([], WORKSPACE), how: 'wait', foreign: false },
  // replaces the workspace, or lets the card go: stops a boot
  leave: { claims: claims(EVERYTHING), how: 'stop', foreign: true },
  release: { claims: claims(['card', 'library', 'selection', EMULATOR], WORKSPACE), how: 'stop', foreign: true },
  interrupt: { claims: claims(EVERYTHING), how: 'interrupt', foreign: true },
  quit: { claims: claims(EVERYTHING), how: 'interrupt', foreign: false, once: 'Already quitting.' },
  // selects the app's target and writes the document's target field
  target: { claims: claims(['selection'], WORKSPACE), how: 'order', foreign: true },
  // a device's own event: the device connection, and the document's machine field. It reads the selection, so it waits for a pick in progress
  // and is planned on its result (`onDevice` is false until the pick has selected the device)
  device: { claims: claims(['target:device'], [...WORKSPACE, 'selection']), how: 'latest', foreign: false },
  // a cold boot finished: it reads the running emulator, so it waits for the boot that raised it
  checkpoint: { claims: claims(WRITE.holds, [...WORKSPACE, EMULATOR]), how: 'latest', foreign: false },
  event: { claims: EMULATOR_CLAIMS, how: 'latest', foreign: false },
  autosave: { claims: WRITE, how: 'drop', foreign: true, idle: true },
};

/** The claims of a command of this class: what a run of it holds until its boot step starts. */
export const claimsOf = (admission: Admission): Claims => CLASSES[admission].claims;

/** Something that holds what a command may need: a run of the session (the main run or one beside it), or another owner's job. */
interface Holder {
  label: string;
  claims: Claims;
  /** The run, or the hold. */
  run?: RunFacts;
  hold?: Hold;
  main?: boolean;
}

/** The run can be cancelled at once: a boot stops, and a run that only asks has had no effect and has nothing to lose. */
const preemptible = (run: RunFacts) => run.booting || run.asking;

const waitFor = (label: string, holder?: string) => wait(`Wait for ${label} to finish`, holder);
const waitOn = (holder: Holder) => waitFor(holder.label, holder.hold && holder.label);

/** A leave stops a job of the library or the emulator that can be cancelled (a boot, a reload, an import). A write, and a job on a target (it holds the selection), are waited for. */
const stoppable = ({ hold }: Holder) => !!hold?.cancellable && !takes(hold.claims, 'selection');

/** Behind a run that is no boot: refused, except behind the autosave, which a command waits for in the one slot. */
const behind = (holder: Holder, next: CommandKind | undefined): Admit | Refusal =>
  holder.main && holder.run!.background && !next ? 'queue' : waitOn(holder);

interface Meeting {
  conflicts: Holder[];
  next: CommandKind | undefined;
  run: RunFacts | undefined;
  claims: Claims;
}

const HOWS: Record<How, (meeting: Meeting) => Admit | Refusal> = {
  wait: ({ conflicts, next }) => behind(conflicts[0]!, next),
  join({ conflicts, next, claims: own }) {
    const joined = conflicts.every(({ run }) => run && !run.background && sameClaims(own, run.claims));
    return joined ? 'beside' : behind(conflicts[0]!, next);
  },
  stop({ conflicts, next }) {
    const stuck = conflicts.find((c) => c.hold && !stoppable(c));
    if (stuck) return waitOn(stuck);
    const blocked = conflicts.find((c) => c.main && !preemptible(c.run!));
    return blocked ? behind(blocked, next) : 'interrupt';
  },
  interrupt({ conflicts }) {
    const blocked = conflicts.find((c) => (c.main && !preemptible(c.run!)) || (c.hold && !c.hold.cancellable));
    return blocked ? 'queue' : 'interrupt';
  },
  order({ conflicts }) {
    const other = conflicts.find((c) => c.hold);
    return other ? waitOn(other) : 'after';
  },
  latest: () => 'latest',
  drop: () => dropped(BUSY),
};

/** What a command of any class gets before the app's first workspace is open (the commands `starting` runs have their own entry). */
export function beforeFirst(admission: Admission): Refusal {
  const { how } = CLASSES[admission];
  return how === 'drop' || how === 'latest' ? dropped('The app is starting.') : wait('Wait for the workspace to open.');
}

/** How `kind` of the given class is taken in the facts' state, or why it is not. Not called while the app starts. */
export function admit(facts: SessionFacts, kind: CommandKind, admission: Admission): Admit | Refusal {
  const { state } = facts;
  const cls = CLASSES[admission];
  if (state.kind === 'quitting') {
    if (cls.once) return dropped(cls.once);
    if (cls.how === 'drop' || cls.how === 'latest') return dropped('The app is quitting.');
    return wait('The app is quitting.');
  }
  if (state.kind === 'starting') return beforeFirst(admission);
  const { run, next } = state;
  const sides = state.sides ?? [];
  if (cls.once && (run?.command === kind || next === kind)) return dropped(cls.once);
  // the main run first, then the runs beside it, then what other owners hold: the reason names the first
  if (cls.idle && (run || sides.length || facts.holds.length)) return dropped(BUSY);
  const holders: Holder[] = [
    ...(run ? [{ label: run.label, claims: run.claims, run, main: true }] : []),
    ...sides.map((side) => ({ label: side.label, claims: side.claims, run: side })),
    ...(cls.foreign ? facts.holds.map((hold) => ({ label: hold.label, claims: hold.claims, hold })) : []),
  ];
  const conflicts = holders.filter((holder) => clash(cls.claims, holder.claims));
  // what holds nothing (a pure edit) is never the run: it is done within its step and keeps nothing waiting
  if (!conflicts.length) return run || sides.length || !cls.claims.holds.length ? 'beside' : 'run';
  return HOWS[cls.how]({ conflicts, next, run, claims: cls.claims });
}
