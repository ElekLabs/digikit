import type { LogKindName, RuntimeEvent, RuntimeEvents, Clock, WaitRecord } from '@digi/dk-session';
import { pollUntil, waitClock } from '../emulated-clock.ts';
import type { Input, Key } from '../../../target/src/input.ts';
import type { StackView } from '../boot-window.ts';
import type { Session } from '../device/session.ts';
import { appendFileSync } from 'node:fs';
import { recordPhase } from '../emulator/timing.ts';
import type { RuntimeViews } from './runtime-views.ts';

// Diagnostic: DIGI_VIEWLOG=PATH (or 1: out/traces/viewlog.ndjson) appends the view stack (object:class:opaque, top first) before and after each tap and turn.
const viewLog = process.env.DIGI_VIEWLOG
  ? process.env.DIGI_VIEWLOG === '1'
    ? new URL('../../../../out/traces/viewlog.ndjson', import.meta.url).pathname
    : process.env.DIGI_VIEWLOG
  : undefined;

/** What a `Ui` call waits for after its input. */
/** `T` is what a `state` reads and `done` judges (inferred from the call). */
export type Until<T = unknown> =
  | { event: LogKindName; match?: (e: RuntimeEvent) => boolean; withinMs?: number }
  | { state: () => Promise<T>; done: (v: T) => boolean; withinMs?: number; what?: string }
  | { drained: true; withinMs?: number } // status.cf.input_pending === 0 && status.scheduled_inputs === 0
  // The top view becomes the named view (`[ui.views]` of the device file). With digikit/debug on the card the firmware's VIEW_CHANGED to that class ends the wait (the observer is armed
  // before the input); a runtime without it reads the top of the view stack from guest memory: a view of that class that was not the top view before the input. The rig picks, not the caller. Use it after an input that opens, closes or replaces a view (SETTINGS, a YES/NO modal, a pattern list); a change inside one view
  // (a cursor, a knob) is no view change: wait for its own event or state.
  | { view: string; withinMs?: number }
  // A predicate over the firmware's view stack read from guest memory (no debug module): the stack now (top view first) and before the input. The identity of a view, not a name.
  | { stack: (now: StackView[], before: StackView[]) => boolean; withinMs?: number; what?: string }
  | { ms: number; why: string }; // explicit fixed wait

/** What identifies a view stack: the objects and classes, top first. */
export const stackKey = (stack: StackView[]): string => stack.map((v) => `${v.view}:${v.vptr}`).join(',');

/** The stack changed since before the input (a view opened, closed or replaced): a proxy for a view the device file does not name, read from guest memory without the debug module. */
export const stackChanged = (now: StackView[], before: StackView[]): boolean => stackKey(now) !== stackKey(before);

/** The view on top is not the one that was on top before the input (a view opened over it, closed or replaced). */
export const topChanged = (now: StackView[], before: StackView[]): boolean => now[0]?.view !== before[0]?.view;

const untilKind = <T>(until: Until<T>): string =>
  'event' in until
    ? 'event'
    : 'state' in until
      ? 'state'
      : 'drained' in until
        ? 'drained'
        : 'view' in until
          ? 'view'
          : 'stack' in until
            ? 'stack'
            : 'time';

/** What a wait took before the input: the view stack. */
export interface Before {
  stack?: StackView[];
  /** The generation of the armed view observer, when digikit/debug is on the card (a named `view` then ends on its VIEW_CHANGED). */
  generation?: number;
}

/** Panel inputs and the waits after them, over one `Input`; the waits use the clock and the events of `rt.listen()`. */
export class Ui {
  private readonly input: Input;
  private readonly clock: Clock;
  private readonly events: () => RuntimeEvents | undefined;
  private readonly record: (r: WaitRecord) => void;
  private readonly session: Pick<Session, 'status'>;
  private readonly views: (() => Promise<StackView[]>) | undefined;
  private readonly classOf: ((name: string) => number) | undefined;
  private readonly observer: RuntimeViews | undefined;

  constructor(
    input: Input,
    clock: Clock,
    events: () => RuntimeEvents | undefined,
    record: (r: WaitRecord) => void,
    session: Pick<Session, 'status'>,
    views?: () => Promise<StackView[]>,
    classOf?: (name: string) => number,
    observer?: RuntimeViews,
  ) {
    this.views = views;
    this.classOf = classOf;
    this.observer = observer;
    this.input = input;
    this.clock = clock;
    this.events = events;
    this.record = record;
    this.session = session;
  }

  async tap<T>(key: Key, opts: { until: Until<T>; holdMs?: number; held?: Key }): Promise<void> {
    const { until, holdMs = 20, held } = opts;
    const start = performance.now();
    const before = await this.before(until);
    const logged = await this.logStack('before', `tap ${key}`, until);
    try {
      if (held !== undefined) await this.input.button(held, true);
      try {
        await this.input.tap(key, holdMs);
      } finally {
        if (held !== undefined) await this.input.button(held, false);
      }
      await this.wait(until, before);
      if (logged) await this.logStack('after', `tap ${key}`, until);
    } finally {
      recordPhase('ui.tap', performance.now() - start, { key, until: untilKind(until) });
    }
  }

  async hold<T>(key: Key, down: boolean, until: Until<T>): Promise<void> {
    await this.input.button(key, down);
    await this.wait(until);
  }

  async turn<T>(encoder: Key, detents: number, opts: { until: Until<T> }): Promise<void> {
    const start = performance.now();
    const before = await this.before(opts.until);
    const logged = await this.logStack('before', `turn ${encoder}`, opts.until);
    try {
      await this.input.turn(encoder, detents);
      await this.wait(opts.until, before);
      if (logged) await this.logStack('after', `turn ${encoder}`, opts.until);
    } finally {
      recordPhase('ui.turn', performance.now() - start, { key: encoder, until: untilKind(opts.until) });
    }
  }

  private async logStack<T>(phase: 'before' | 'after', input: string, until: Until<T>): Promise<boolean> {
    if (!viewLog || !this.views) return false;
    const stack = await this.views();
    appendFileSync(
      viewLog,
      `${JSON.stringify({ phase, input, until: untilKind(until), ms: await this.clock.now(), stack: stack.map((v) => `${v.view.toString(16)}:${v.vptr.toString(16)}:${v.opaque}`) })}\n`,
    );
    return true;
  }

  /** The firmware's view stack now (top view first); a flow takes it before the input that opens a dialog and waits for the stack to return to it. */
  async stack(): Promise<StackView[]> {
    if (!this.views) throw new Error('this Ui has no view stack reader');
    return this.views();
  }

  /** What a wait needs from before the input: the view stack (for `stack` and for a named `view`; a name the device file lacks fails before the input). */
  private async before<T>(until: Until<T>): Promise<Before> {
    if ('view' in until) {
      if (!this.classOf) throw new Error('this Ui has no view names');
      this.classOf(until.view);
    }
    if ('view' in until || 'stack' in until) {
      if (!this.views) throw new Error('this Ui has no view stack reader');
      const stack = await this.views();
      if ('view' in until && this.observer && (await this.observer.loaded()))
        return { stack, generation: await this.observer.arm() };
      return { stack };
    }
    return {};
  }

  /** `before` is what `tap` and `turn` took before the input; a bare `wait({ view })` or `wait({ stack })` reads the stack now. */
  async wait<T>(until: Until<T>, before?: Before): Promise<void> {
    if ('view' in until) {
      const read = this.views;
      if (!read || !this.classOf) throw new Error('this Ui has no view stack reader');
      const prepared = before ?? (await this.before(until));
      if (prepared.generation !== undefined && this.observer) {
        const events = await this.observer.events();
        await events.until('VIEW_CHANGED', this.observer.matchView(until.view, prepared.generation), {
          withinMs: until.withinMs ?? 5000,
        });
        return;
      }
      const was = (prepared.stack ?? (await read()))[0]?.view;
      const classId = this.classOf(until.view);
      await pollUntil(this.clock, read, (now: StackView[]) => now[0]?.vptr === classId && now[0].view !== was, {
        withinMs: until.withinMs ?? 5000,
        message: `the top view is ${until.view}`,
        intervalMs: 50,
        onWait: this.record,
      });
    } else if ('stack' in until) {
      const read = this.views;
      if (!read) throw new Error('this Ui has no view stack reader');
      const was = before?.stack ?? (await read());
      await pollUntil(this.clock, read, (now: StackView[]) => until.stack(now, was), {
        withinMs: until.withinMs ?? 5000,
        message: until.what ?? 'view stack predicate',
        intervalMs: 50,
        onWait: this.record,
      });
    } else if ('event' in until) {
      const events = this.events();
      if (!events) throw new Error('call rt.listen() before waiting on an event');
      await events.until(until.event, until.match, { withinMs: until.withinMs ?? 2000 });
    } else if ('state' in until) {
      await pollUntil(this.clock, until.state, until.done, {
        withinMs: until.withinMs ?? 30_000,
        message: until.what ?? 'state',
        intervalMs: 50,
        onWait: this.record,
      });
    } else if ('drained' in until) {
      await pollUntil(
        this.clock,
        async () => {
          const status = await this.session.status();
          return status.cf.input_pending === 0 && status.scheduled_inputs === 0;
        },
        Boolean,
        { withinMs: until.withinMs ?? 30_000, message: 'inputs drained', intervalMs: 50, onWait: this.record },
      );
    } else {
      const start = performance.now();
      const clockStart = await this.clock.now();
      await waitClock(this.clock, until.ms);
      this.record({
        kind: 'time',
        what: until.why,
        clockMs: (await this.clock.now()) - clockStart,
        wallMs: performance.now() - start,
        ok: true,
      });
    }
  }

  /** The same Ui over another input (remote, probe). */
  with(input: Input): Ui {
    return new Ui(input, this.clock, this.events, this.record, this.session, this.views, this.classOf, this.observer);
  }
}
