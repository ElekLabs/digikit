// The queue admits commands: one run at a time, one `next` slot, and the side runs admitted beside the run. The planner decides how a command is taken
// (`admission`: the Queue table of docs/design/workspace-session.md); this carries it out: run it, run it beside (a tracked side run with its own
// AbortController), refuse it with the reason, wait for the run in `next`, run it after the runs that hold what it needs, drop it, keep it as the
// latest of its kind, or interrupt a boot and wait for the side runs. A command that waited is planned again when it runs, on the state as it is then.
// Every run, main or beside, holds its claims (`resources.ts`) until it ends; the queue knows nothing of a command but what it holds.
import { createSignal } from 'solid-js';
import type { Command, CommandKind } from './command';
import { dropped, wait, type Admit, type Refusal, type Result } from './plan';
import { BOOTING, clash, sameClaims, type Claims } from './resources';
import type { RunFacts } from './session-state';
import type { RunHooks } from './executor';

/** How long a command waits for the run in front of it before it asks about the write. */
export const WRITES_WAIT_MS = 30_000;

/** The answer to the question of a slow write: go on without it, wait again, or stay (Cancel). */
export type SlowChoice = 'leave' | 'wait' | 'cancel';

/**
 * Wait for the writes that run, at most `ms` at a time. A write that is still running then is asked about: Keep Waiting waits again, the
 * other button goes on without it, Cancel stays. The write itself is never stopped (a big base copy takes the time it takes).
 */
export async function settleWrites(options: {
  idleWithin(ms: number): Promise<boolean>;
  ask(): Promise<SlowChoice>;
  ms?: number;
}): Promise<'idle' | 'anyway' | 'cancel'> {
  for (;;) {
    if (await options.idleWithin(options.ms ?? WRITES_WAIT_MS)) return 'idle';
    const choice = await options.ask();
    if (choice === 'leave') return 'anyway';
    if (choice === 'cancel') return 'cancel';
  }
}

/** `done` settles within `ms`. */
async function settlesWithin(done: Promise<unknown>, ms: number): Promise<boolean> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<false>((resolve) => (timer = setTimeout(() => resolve(false), ms)));
  try {
    return await Promise.race([done.then(() => true as const), late]);
  } finally {
    clearTimeout(timer);
  }
}

/** The run's name before its plan is known: it is asking its questions. */
const ASKING = 'the open question';

export interface QueueDeps {
  /** How the planner takes the command on the facts now. */
  admission(command: Command): Admit | Refusal;
  /** What a run of the command holds until its boot step starts. */
  claims(command: Command): Claims;
  /** The executor on a command, with the hooks of its run. */
  execute(command: Command, hooks: RunHooks): Promise<Result>;
  /** Ask each holder that can stop to stop, and settle when nothing runs: a boot the controller started itself. */
  stopHolds(): Promise<void>;
  /** The question of a write that takes too long, as `command` leaves the workspace. */
  slow(command: Command): Promise<SlowChoice>;
}

interface Run {
  facts: RunFacts;
  /** What the run holds besides its boot step: the claims of its command. */
  own: Claims;
  ctrl: AbortController;
  done: Promise<Result>;
}

interface Waiting {
  command: Command;
  resolve(result: Result | Promise<Result>): void;
}

export function createQueue(deps: QueueDeps) {
  const [run, setRun] = createSignal<RunFacts>();
  const [next, setNext] = createSignal<CommandKind>();
  /** The side runs as the facts show them: what each holds (a command that needs it waits for the run). */
  const [sideFacts, setSideFacts] = createSignal<RunFacts[]>([]);
  let active: Run | undefined;
  /** The runs admitted beside the run: a Save beside a boot, an edit. Tracked, so a leave waits for them. */
  const sides = new Set<Run>();
  let waiting: Waiting | undefined;
  /** Commands that run once the runs that hold what they need have ended (`after`, `latest`), in the order they arrived. */
  let waiters: (Waiting & { latest: boolean })[] = [];

  const asking = (command: Command, own: Claims): RunFacts => ({
    command: command.kind,
    label: ASKING,
    background: false,
    asking: true,
    booting: false,
    leaves: false,
    claims: own,
  });

  /** A boot step holds the emulator's life alone: the rest of what the run holds is free for it, and back when the step ends. */
  const holding = (mine: Run, patch: Partial<RunFacts>) => {
    Object.assign(mine.facts, patch);
    if ('booting' in patch) mine.facts.claims = patch.booting ? BOOTING : mine.own;
  };

  /** The runs that hold what the command needs. */
  const holders = (command: Command): Run[] => {
    const needs = deps.claims(command);
    return [...(active ? [active] : []), ...sides].filter((held) => clash(needs, held.facts.claims));
  };

  /** A command that runs beside the run in progress: its own run, tracked, with its own abort. It plans on the facts with the other run in them. */
  function side(command: Command): Promise<Result> {
    const own = deps.claims(command);
    const mine = { facts: asking(command, own), own, ctrl: new AbortController() } as Run;
    const labels = () => setSideFacts([...sides].map((run) => ({ ...run.facts })));
    const hooks: RunHooks = {
      signal: mine.ctrl.signal,
      abort: () => mine.ctrl.abort(),
      beside: { others: () => [...sides].filter((other) => other !== mine).map((other) => ({ ...other.facts })) },
      progress(patch) {
        holding(mine, patch);
        labels();
      },
    };
    sides.add(mine);
    labels();
    const finish = (result: Result): Result => {
      sides.delete(mine);
      labels();
      wake();
      return result;
    };
    mine.done = deps.execute(command, hooks).then(finish, (error: unknown) => finish({ kind: 'failed', error }));
    return mine.done;
  }

  function start(command: Command, gate?: RunHooks['gate']): Promise<Result> {
    const own = deps.claims(command);
    const facts = asking(command, own);
    const mine = { facts, own, ctrl: new AbortController() } as Run;
    const hooks: RunHooks = {
      signal: mine.ctrl.signal,
      abort: () => mine.ctrl.abort(),
      gate,
      progress(patch) {
        if (active !== mine) return;
        holding(mine, patch);
        setRun({ ...facts });
      },
    };
    active = mine;
    setRun({ ...facts });
    // The run's end is one step of the queue's state: it clears the run and takes what waits, before `done` settles for anyone. A command
    // admitted while the run is `active` therefore always has a drain ahead of it.
    const finish = (result: Result): Result => {
      // a run that was passed by an interrupt or a "go on anyway" leaves the state to the one that replaced it
      if (active === mine) {
        active = undefined;
        setRun(undefined);
        drain();
        wake();
      }
      return result;
    };
    mine.done = deps.execute(command, hooks).then(finish, (error: unknown) => finish({ kind: 'failed', error }));
    return mine.done;
  }

  /** The run ended: the command that waits goes first, planned again on the state as it is now. */
  function drain() {
    if (!waiting) return;
    const taken = waiting;
    waiting = undefined;
    setNext(undefined);
    taken.resolve(start(taken.command));
  }

  /** What waits in `next` gives way to the command that takes its place: it was admitted on a state that is gone. */
  function replaceWaiting() {
    waiting?.resolve(dropped('Another command took the place of this one.'));
    waiting = undefined;
    setNext(undefined);
  }

  /** The command waits in `next`, behind `behind`, and asks about the write when that takes too long. */
  function enqueue(command: Command, behind: Run): Promise<Result> {
    replaceWaiting();
    return new Promise<Result>((resolve) => {
      const mine: Waiting = { command, resolve };
      waiting = mine;
      setNext(command.kind);
      void settleWrites({
        idleWithin: (ms) => settlesWithin(behind.done, ms),
        ask: () => deps.slow(command),
      }).then((outcome) => {
        // it ran when the run ended, or another command has the slot
        if (outcome === 'idle' || waiting !== mine) return;
        waiting = undefined;
        setNext(undefined);
        resolve(outcome === 'cancel' ? { kind: 'refused', why: 'cancelled' } : start(command));
      });
    });
  }

  /**
   * The command is made ready while the run it pre-empts goes on (a boot, or a run that only asks) or something else holds the emulator: its
   * questions first, then the run is cancelled. A boot must have ended before the command goes on; a question has nothing to wait for. The side
   * runs (a Save beside the boot) are waited for, never stopped: a write takes the time it takes. The holds of other owners that can be cancelled are
   * stopped once the boot has ended.
   */
  function interrupt(command: Command): Promise<Result> {
    const preempted = active;
    return start(command, async () => {
      if (preempted) {
        preempted.ctrl.abort();
        if (preempted.facts.booting) await preempted.done;
      }
      // after the boot: the idle check of the holds includes the session's own emulator job, and a job of another owner (a build) that can be
      // cancelled is beside the boot just the same. It is a no-op when nothing else runs.
      await deps.stopHolds();
      await Promise.allSettled([...sides].map((run) => run.done));
    });
  }

  /**
   * The command waits for the runs that hold what it needs, and is admitted again when they have ended (the others that waited for them were admitted
   * first). The newest `latest` command that needs the same resources replaces an older one that still waits.
   */
  function waitFor(command: Command, latest: boolean): Promise<Result> {
    if (latest) {
      const needs = deps.claims(command);
      const same = (w: (typeof waiters)[number]) => w.latest && sameClaims(deps.claims(w.command), needs);
      for (const older of waiters.filter(same)) older.resolve(dropped('A newer event took the place of this one.'));
      waiters = waiters.filter((w) => !same(w));
    }
    return new Promise<Result>((resolve) => waiters.push({ command, resolve, latest }));
  }

  /** A run ended: what no longer waits for any run is admitted again, in order. */
  function wake() {
    const ready = waiters.filter((w) => !holders(w.command).length);
    waiters = waiters.filter((w) => !ready.includes(w));
    for (const w of ready) w.resolve(submit(w.command));
  }

  function submit(command: Command): Promise<Result> {
    const how = deps.admission(command);
    if (typeof how === 'object') return Promise.resolve(how);
    switch (how) {
      case 'run':
        return start(command);
      case 'beside':
        return side(command);
      case 'interrupt':
        return interrupt(command);
      case 'queue':
        // behind a run, which ends and takes it; a hold of another owner (a recording) tells nothing of when it ends
        return active ? enqueue(command, active) : Promise.resolve(wait('Wait for the running job to finish.'));
      case 'after':
        return waitFor(command, false);
      case 'latest':
        return waitFor(command, true);
    }
  }

  return {
    /** The run in progress, and the command that waits behind it (the state of the session). */
    run,
    next,
    /** The runs beside the run, with what each holds. */
    sides: sideFacts,
    submit,
  };
}

export type Queue = ReturnType<typeof createQueue>;
