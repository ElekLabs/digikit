// The queue admits commands: one run at a time, one `next` slot, and the side runs admitted beside the run. The planner decides how a command is taken
// (`admission`: the Queue table of docs/design/workspace-session.md); this carries it out: run it, run it beside (a tracked side run with its own
// AbortController), refuse it with the reason, wait for the run in `next`, drop it, keep it as the latest of its kind, or interrupt a boot and wait for
// the side runs. A command that waited is planned again when it runs, on the state as it is then.
import { createSignal } from 'solid-js';
import type { Command, CommandKind } from './command';
import { dropped, wait, type Admit, type Refusal, type Result } from './plan';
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
  /** The executor on a command, with the hooks of its run. */
  execute(command: Command, hooks: RunHooks): Promise<Result>;
  /** Ask each holder that can stop to stop, and settle when nothing runs: a boot the controller started itself. */
  stopHolds(): Promise<void>;
  /** The question of a write that takes too long, as `command` leaves the workspace. */
  slow(command: Command): Promise<SlowChoice>;
}

interface Run {
  facts: RunFacts;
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
  /** The labels of the side runs: what the facts say of them (a command that needs the workspace waits for the first). */
  const [sideLabels, setSideLabels] = createSignal<string[]>([]);
  let active: Run | undefined;
  /** The runs admitted beside the run: a Save beside a boot, an edit. Tracked, so a leave waits for them. */
  const sides = new Set<Run>();
  let waiting: Waiting | undefined;
  /** Events kept as the latest of their kind while a run runs. */
  const latest = new Map<CommandKind, Waiting>();

  const asking = (command: Command): RunFacts => ({
    command: command.kind,
    label: ASKING,
    background: false,
    asking: true,
    booting: false,
    leaves: false,
  });

  /** A command that runs beside the run in progress: its own run, tracked, with its own abort. It plans on the facts with the other run in them. */
  function side(command: Command): Promise<Result> {
    const mine = { facts: asking(command), ctrl: new AbortController() } as Run;
    // what the facts say of the side runs: the ones that take time (a write). A pure edit is done within the step and keeps nothing waiting.
    const labels = () =>
      setSideLabels([...sides].filter((run) => run.facts.opensJobs !== false).map((run) => run.facts.label));
    const hooks: RunHooks = {
      signal: mine.ctrl.signal,
      abort: () => mine.ctrl.abort(),
      beside: true,
      progress(patch) {
        Object.assign(mine.facts, patch);
        labels();
      },
    };
    sides.add(mine);
    labels();
    const finish = (result: Result): Result => {
      sides.delete(mine);
      labels();
      return result;
    };
    mine.done = deps.execute(command, hooks).then(finish, (error: unknown) => finish({ kind: 'failed', error }));
    return mine.done;
  }

  function start(command: Command, gate?: RunHooks['gate']): Promise<Result> {
    const facts = asking(command);
    const mine = { facts, ctrl: new AbortController() } as Run;
    const hooks: RunHooks = {
      signal: mine.ctrl.signal,
      abort: () => mine.ctrl.abort(),
      gate,
      progress(patch) {
        if (active !== mine) return;
        Object.assign(facts, patch);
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
      }
      return result;
    };
    mine.done = deps.execute(command, hooks).then(finish, (error: unknown) => finish({ kind: 'failed', error }));
    return mine.done;
  }

  /** The run ended: the command that waits goes first, then the events. Each is planned again on the state as it is now. */
  function drain() {
    if (waiting) {
      const taken = waiting;
      waiting = undefined;
      setNext(undefined);
      taken.resolve(start(taken.command));
      return;
    }
    const first = latest.entries().next();
    if (first.done) return;
    const [kind, taken] = first.value;
    latest.delete(kind);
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
   * runs (a Save beside the boot) are waited for, never stopped: a write takes the time it takes.
   */
  function interrupt(command: Command): Promise<Result> {
    const preempted = active;
    return start(command, async () => {
      if (!preempted) await deps.stopHolds();
      else {
        preempted.ctrl.abort();
        if (preempted.facts.booting) await preempted.done;
      }
      await Promise.allSettled([...sides].map((run) => run.done));
    });
  }

  function keepLatest(command: Command): Promise<Result> {
    latest.get(command.kind)?.resolve(dropped('A newer event took the place of this one.'));
    return new Promise<Result>((resolve) => latest.set(command.kind, { command, resolve }));
  }

  return {
    /** The run in progress, and the command that waits behind it (the state of the session). */
    run,
    next,
    /** The labels of the runs beside the run. */
    sides: sideLabels,
    submit(command: Command): Promise<Result> {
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
        case 'latest':
          return keepLatest(command);
      }
    },
  };
}

export type Queue = ReturnType<typeof createQueue>;
