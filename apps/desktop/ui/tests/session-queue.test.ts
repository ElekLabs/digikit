import { createRoot } from 'solid-js';
import { expect, onTestFinished, test, vi } from 'vitest';
import type { Command } from '../src/session/command';
import type { RunHooks } from '../src/session/executor';
import { dropped, wait, type Admit, type Plan, type Refusal, type Result } from '../src/session/plan';
import { createQueue, settleWrites, type SlowChoice } from '../src/session/queue';
import { BOOTING, claims, type Claims } from '../src/session/resources';
import { slowPrompt } from '../src/workspace/workspace-decisions';

const save: Command = { kind: 'save' };
const close: Command = { kind: 'close' };
const quit: Command = { kind: 'quit' };

/** A run the test ends by hand. */
function runs() {
  const open: { command: Command; hooks: RunHooks; end(result?: Result): void }[] = [];
  const execute = vi.fn(
    (command: Command, hooks: RunHooks) =>
      new Promise<Result>((resolve) =>
        open.push({ command, hooks, end: (result = { kind: 'done' }) => resolve(result) }),
      ),
  );
  return { open, execute };
}

function setup(
  admission: (command: Command) => Admit | Refusal = () => 'run',
  slow: SlowChoice[] = [],
  held: (command: Command) => Claims = () => claims(['card']),
) {
  const { open, execute } = runs();
  const ask = vi.fn(async (_command: Command) => slow.shift() ?? 'wait');
  const stopHolds = vi.fn(async () => {});
  const queue = createRoot((dispose) => {
    onTestFinished(dispose);
    return createQueue({ admission, claims: held, execute, stopHolds, slow: ask });
  });
  return { queue, open, execute, ask, stopHolds };
}

test('a refusal, a drop and a wait are answered at once and run nothing', async () => {
  const refusals: Refusal[] = [
    { kind: 'refused', why: 'hidden' },
    wait('Wait for Saving workspace to finish'),
    dropped('Already quitting.'),
  ];
  for (const refusal of refusals) {
    const { queue, execute } = setup(() => refusal);
    expect(await queue.submit(save)).toEqual(refusal);
    expect(execute).not.toHaveBeenCalled();
    expect(queue.run()).toBeUndefined();
  }
});

test('a command that runs is the run until it ends, and reports how far it is', async () => {
  const { queue, open } = setup();
  const done = queue.submit(save);
  expect(queue.run()).toMatchObject({ command: 'save', booting: false, asking: true });
  open[0]!.hooks.progress({ label: 'Saving workspace', asking: false });
  expect(queue.run()).toMatchObject({ label: 'Saving workspace', asking: false });
  open[0]!.end();
  expect(await done).toEqual({ kind: 'done' });
  expect(queue.run()).toBeUndefined();
});

test('a command that waits takes the next slot, and is planned again when the run ends', async () => {
  const { queue, open, execute } = setup((command) => (command === close ? 'queue' : 'run'));
  const first = queue.submit(save);
  const second = queue.submit(close);
  expect(queue.next()).toBe('close');
  expect(execute).toHaveBeenCalledOnce();
  open[0]!.end();
  await first;
  // the executor plans a command when it starts: the wait has not planned it
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(2));
  expect(execute.mock.calls[1]![0]).toBe(close);
  expect(queue.next()).toBeUndefined();
  expect(queue.run()).toMatchObject({ command: 'close' });
  open[1]!.end({ kind: 'cancelled' });
  expect(await second).toEqual({ kind: 'cancelled' });
});

test('a command that arrives as a run ends is run once: waiting behind it or, after it, on its own', async () => {
  const held: { queue?: ReturnType<typeof setup>['queue'] } = {};
  const { queue, open, execute } = setup((command) => (command === save ? 'run' : held.queue!.run() ? 'queue' : 'run'));
  held.queue = queue;
  const first = queue.submit(save);
  // the run has ended for its own code, and the queue has not yet seen the answer
  open[0]!.end();
  const during = queue.submit(close);
  expect(queue.next()).toBe('close');
  await first;
  expect(execute).toHaveBeenCalledTimes(2);
  expect(queue.run(), 'the waiting command took the run').toMatchObject({ command: 'close' });
  expect(queue.next()).toBeUndefined();
  // a command made by the code that awaited the run's answer finds the queue idle
  open[1]!.end();
  await during;
  const after = queue.submit(quit);
  expect(execute).toHaveBeenCalledTimes(3);
  open[2]!.end();
  expect(await after).toEqual({ kind: 'done' });
  expect(execute).toHaveBeenCalledTimes(3);
});

test('a second waiting command takes the slot, and the first is dropped', async () => {
  const { queue, open } = setup((command) => (command === save ? 'run' : 'queue'));
  void queue.submit(save);
  const first = queue.submit(close);
  const second = queue.submit(quit);
  expect(await first).toMatchObject({ kind: 'refused', why: 'dropped' });
  expect(queue.next()).toBe('quit');
  open[0]!.end();
  await vi.waitFor(() => expect(open).toHaveLength(2));
  expect(open[1]!.command).toBe(quit);
  open[1]!.end();
  expect(await second).toEqual({ kind: 'done' });
});

test('an event is kept as the latest of its kind while a run runs, and runs when it is idle', async () => {
  const held: { queue?: ReturnType<typeof setup>['queue'] } = {};
  const { queue, open } = setup((command) => (command.kind !== 'save' && held.queue!.run() ? 'latest' : 'run'));
  held.queue = queue;
  void queue.submit(save);
  const first = queue.submit({ kind: 'deviceConnected', device: 'model-a', at: '1' });
  const second = queue.submit({ kind: 'deviceConnected', device: 'model-a', at: '2' });
  expect(await first).toMatchObject({ kind: 'refused', why: 'dropped' });
  open[0]!.end();
  await vi.waitFor(() => expect(open).toHaveLength(2));
  expect(open[1]!.command).toEqual({ kind: 'deviceConnected', device: 'model-a', at: '2' });
  open[1]!.end();
  expect(await second).toEqual({ kind: 'done' });
});

test('a command that interrupts a boot starts at once, and its gate aborts the boot, waits for it to end, then stops the holds', async () => {
  const { queue, open, stopHolds } = setup((command) => (command === save ? 'run' : 'interrupt'));
  void queue.submit(save);
  open[0]!.hooks.progress({ booting: true });
  void queue.submit(close);
  expect(open).toHaveLength(2); // its questions come first, while the boot goes on
  expect(open[0]!.hooks.signal.aborted).toBe(false);
  let gated = false;
  void open[1]!.hooks.gate!({} as never).then(() => (gated = true));
  expect(open[0]!.hooks.signal.aborted).toBe(true);
  await Promise.resolve();
  expect(gated, 'the gate waits for the boot to end').toBe(false);
  expect(stopHolds, 'the holds are stopped after the boot has ended').not.toHaveBeenCalled();
  open[0]!.end({ kind: 'cancelled' });
  await vi.waitFor(() => expect(gated).toBe(true));
  expect(stopHolds).toHaveBeenCalledOnce();
  // the boot's end does not clear the run that replaced it
  expect(queue.run()).toMatchObject({ command: 'close' });
});

test('a command that pre-empts a run that only asks starts at once and cancels the question, with no boot to wait for', async () => {
  const { queue, open, stopHolds } = setup((command) => (command === save ? 'run' : 'interrupt'));
  void queue.submit(save);
  void queue.submit(close);
  expect(open).toHaveLength(2);
  await open[1]!.hooks.gate!({} as never);
  expect(open[0]!.hooks.signal.aborted, 'the question is cancelled').toBe(true);
  expect(stopHolds).toHaveBeenCalledOnce();
  expect(queue.run()).toMatchObject({ command: 'close' });
});

test('a command that interrupts with no run of ours asks the other holders to stop', async () => {
  const { queue, open, stopHolds } = setup(() => 'interrupt');
  void queue.submit(close);
  await open[0]!.hooks.gate!({} as never);
  expect(stopHolds).toHaveBeenCalledOnce();
});

test('a command that waits asks about a write that takes 30 s: Keep Waiting asks again, Cancel stays, the leave button goes on', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const admission = (command: Command) => (command === save ? 'run' : 'queue');

  const waiting = setup(admission, ['wait', 'cancel']);
  void waiting.queue.submit(save);
  const stayed = waiting.queue.submit(close);
  await vi.advanceTimersByTimeAsync(29_999);
  expect(waiting.ask).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(1);
  expect(waiting.ask).toHaveBeenCalledExactlyOnceWith(close);
  await vi.advanceTimersByTimeAsync(30_000);
  expect(waiting.ask).toHaveBeenCalledTimes(2);
  expect(await stayed).toEqual({ kind: 'refused', why: 'cancelled' });
  expect(waiting.queue.next()).toBeUndefined();
  expect(waiting.open, 'the write was never stopped').toHaveLength(1);

  const leaving = setup(admission, ['leave']);
  void leaving.queue.submit(save);
  const left = leaving.queue.submit(close);
  await vi.advanceTimersByTimeAsync(30_000);
  expect(leaving.open).toHaveLength(2);
  expect(leaving.open[1]!.command).toBe(close);
  expect(leaving.queue.next()).toBeUndefined();
  leaving.open[1]!.end();
  expect(await left).toEqual({ kind: 'done' });
});

test('a write that ends in time never asks', async () => {
  vi.useFakeTimers();
  onTestFinished(() => void vi.useRealTimers());
  const { queue, open, ask } = setup((command) => (command === save ? 'run' : 'queue'));
  void queue.submit(save);
  void queue.submit(close);
  await vi.advanceTimersByTimeAsync(10_000);
  open[0]!.end();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(ask).not.toHaveBeenCalled();
});

test('settleWrites goes on at once when the writes end in time, and asks only when they do not', async () => {
  const ask = vi.fn<() => Promise<SlowChoice>>();
  const idleWithin = vi.fn().mockResolvedValue(true);
  expect(await settleWrites({ idleWithin, ask })).toBe('idle');
  expect(idleWithin).toHaveBeenCalledWith(30_000);
  expect(ask).not.toHaveBeenCalled();
});

test('settleWrites asks again after Keep Waiting, goes on after the leave button, and stops at Cancel', async () => {
  const idleWithin = vi.fn().mockResolvedValue(false);
  const ask = vi.fn<() => Promise<SlowChoice>>().mockResolvedValueOnce('wait').mockResolvedValueOnce('leave');
  expect(await settleWrites({ idleWithin, ask })).toBe('anyway');
  expect(idleWithin).toHaveBeenCalledTimes(2);
  ask.mockResolvedValueOnce('cancel');
  expect(await settleWrites({ idleWithin, ask })).toBe('cancel');
  idleWithin.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
  ask.mockResolvedValueOnce('wait');
  expect(await settleWrites({ idleWithin, ask, ms: 5 })).toBe('idle');
  expect(idleWithin).toHaveBeenLastCalledWith(5);
});

test('the prompt names the action that goes on anyway', () => {
  expect(slowPrompt('quit')).toEqual({
    message: 'Saving is taking too long.',
    leave: 'Quit Anyway',
    wait: 'Keep Waiting',
  });
  expect(slowPrompt('close').leave).toBe('Close Anyway');
});

const boot: Command = { kind: 'start' };

test('a command admitted beside a run is a tracked side run: its own signal, no slot, and the run in front stays the run', async () => {
  const { queue, execute, open } = setup((command) => (command === save ? 'beside' : 'run'));
  void queue.submit(boot);
  open[0]!.hooks.progress({ booting: true });
  const saving = queue.submit(save);
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(2));
  expect(queue.run()).toMatchObject({ command: 'start', booting: true });
  expect(queue.next()).toBeUndefined();
  // a side run plans on the facts with the run in them, and aborts on a signal of its own
  expect(open[1]!.hooks.beside).toBeDefined();
  expect(open[1]!.hooks.signal).not.toBe(open[0]!.hooks.signal);
  open[1]!.hooks.progress({ label: 'Saving workspace' });
  expect(queue.sides().map((run) => run.label)).toEqual(['Saving workspace']);
  open[1]!.end();
  expect(await saving).toEqual({ kind: 'done' });
  expect(queue.sides()).toEqual([]);
  expect(queue.run(), 'the boot is still the run').toMatchObject({ booting: true });
  open[0]!.end();
});

test('an interrupt waits for the side runs, and never stops them: a write takes the time it takes', async () => {
  const { queue, open } = setup((command) => (command === close ? 'interrupt' : command === save ? 'beside' : 'run'));
  void queue.submit(boot);
  open[0]!.hooks.progress({ booting: true });
  void queue.submit(save);
  const closing = queue.submit(close);
  let gated = false;
  const gate = open[2]!.hooks.gate!({} as Plan).then(() => (gated = true));
  open[0]!.end({ kind: 'cancelled' });
  await vi.waitFor(() => expect(open[0]!.hooks.signal.aborted).toBe(true));
  await Promise.resolve();
  expect(gated, 'the write is still going').toBe(false);
  expect(open[1]!.hooks.signal.aborted).toBe(false);
  open[1]!.end();
  await gate;
  open[2]!.end();
  await closing;
});

test('an interrupt stops the boot after its questions, and goes on when the boot has ended', async () => {
  const { queue, open } = setup((command) => (command === close ? 'interrupt' : 'run'));
  void queue.submit(boot);
  open[0]!.hooks.progress({ booting: true });
  const closing = queue.submit(close);
  const gate = open[1]!.hooks.gate!({} as Plan);
  expect(open[0]!.hooks.signal.aborted).toBe(true);
  open[0]!.end({ kind: 'cancelled' });
  await gate;
  open[1]!.end();
  await closing;
  expect(open.map((o) => o.command)).toEqual([boot, close]);
});

const pick = (port: string): Command => ({ kind: 'selectTarget', target: { kind: 'midi', port } });

test('a run holds what its command holds, and only the emulator while its boot step runs', () => {
  const { queue, open } = setup(
    () => 'run',
    [],
    () => claims(['card', 'library'], ['document']),
  );
  void queue.submit(save);
  expect(queue.run()?.claims).toEqual(claims(['card', 'library'], ['document']));
  open[0]!.hooks.progress({ booting: true });
  expect(queue.run()?.claims).toEqual(BOOTING);
  open[0]!.hooks.progress({ booting: false });
  expect(queue.run()?.claims).toEqual(claims(['card', 'library'], ['document']));
});

test('two picks beside a boot run one after the other, and the last one runs last', async () => {
  const needs = (command: Command) => (command.kind === 'selectTarget' ? claims(['selection']) : claims(['card']));
  const held: { queue?: ReturnType<typeof setup>['queue'] } = {};
  const order: string[] = [];
  const { queue, open } = setup(
    (command) => {
      if (command.kind === 'save') return 'run';
      const holders = [held.queue!.run(), ...held.queue!.sides()].filter((run) =>
        run?.claims.holds.includes('selection'),
      );
      return holders.length ? 'after' : held.queue!.run() ? 'beside' : 'run';
    },
    [],
    needs,
  );
  held.queue = queue;
  void queue.submit(save);
  open[0]!.hooks.progress({ booting: true });
  const first = queue.submit(pick('A'));
  const second = queue.submit(pick('B'));
  const third = queue.submit(pick('C'));
  [first, second, third].forEach((done, index) => void done.then(() => order.push('ABC'[index]!)));
  // the first runs beside the boot; the others wait for it, and the queue shows the pick as a side run with what it holds
  expect(open.map((run) => run.command)).toEqual([save, pick('A')]);
  expect(queue.sides().map((side) => side.claims.holds)).toEqual([['selection']]);
  open[1]!.end();
  await first;
  await vi.waitFor(() => expect(open).toHaveLength(3));
  expect(open[2]!.command).toEqual(pick('B'));
  expect(open).toHaveLength(3); // C waits for B
  open[2]!.end();
  await second;
  await vi.waitFor(() => expect(open).toHaveLength(4));
  expect(open[3]!.command).toEqual(pick('C'));
  open[3]!.end();
  expect(await third).toEqual({ kind: 'done' });
  expect(order).toEqual(['A', 'B', 'C']);
});
