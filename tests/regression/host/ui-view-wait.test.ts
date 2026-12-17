import { expect, test } from 'vitest';
import type { Clock } from '@digi/dk-session';
import type { Input, StackView } from '@digi/test-support';
import { RuntimeViews } from '@digi/test-support/rig/runtime-views';
import { Ui, stackChanged } from '../runtime/ui.ts';

const CLASSES: Record<string, number> = { settings: 0x2001 };
const view = (n: number): StackView => ({ view: n, vptr: 0x1000 + n, opaque: 0 });

/** A stack that follows a script: each tap pushes the next stack after `lag` polls (reads). */
function rig(script: StackView[][], lag: number) {
  let taps = 0;
  let now = 0;
  const clock: Clock = { now: async () => now, pause: async (ms: number) => void (now += ms) } as unknown as Clock;
  let stack = script[0]!;
  let step = 0;
  let pending = -1;
  const input = {
    tap: async () => void ((pending = lag), taps++),
    button: async () => {},
    turn: async () => {},
  } as unknown as Input;
  const views = async () => {
    if (pending === 0) stack = script[++step]!;
    if (pending >= 0) pending--;
    return stack;
  };
  const ui = new Ui(
    input,
    clock,
    () => undefined,
    () => {},
    { status: async () => ({}) } as never,
    views,
    (name) => {
      const classId = CLASSES[name];
      if (classId === undefined) throw new Error(`no view "${name}"`);
      return classId;
    },
  );
  return { ui, clock, taps: () => taps };
}

test('a view wait ends when the stack changes after the input, not before', async () => {
  const { ui, clock } = rig([[view(1)], [view(2), view(1)]], 3);
  await ui.tap('YES' as never, { until: { stack: stackChanged } });
  expect(await clock.now()).toBeGreaterThan(0);
});

test('a view wait fails within its bound when the stack never changes', async () => {
  const { ui } = rig([[view(1)], [view(1)]], 0);
  await expect(ui.tap('YES' as never, { until: { stack: stackChanged, withinMs: 300 } })).rejects.toThrow();
});

test('a view wait takes a predicate over the stack now and before the input', async () => {
  const { ui } = rig([[view(1)], [view(2), view(1)]], 1);
  await ui.tap('SETTINGS' as never, { until: { stack: (now, before) => now.length === before.length + 1 } });
});

test('a named view wait ends when the top view is that class and a different object than before the input', async () => {
  const settings = (n: number): StackView => ({ view: n, vptr: CLASSES.settings!, opaque: 1 });
  const { ui } = rig([[view(1)], [settings(5), view(1)]], 1);
  await ui.tap('SETTINGS' as never, { until: { view: 'settings' } });
});

test('a named view that is already on top before the input does not end the wait', async () => {
  const settings: StackView = { view: 5, vptr: CLASSES.settings!, opaque: 1 };
  const { ui } = rig([[settings], [settings]], 0);
  await expect(ui.tap('YES' as never, { until: { view: 'settings', withinMs: 200 } })).rejects.toThrow();
});

test('a view the device file does not name fails before a key is sent', async () => {
  const { ui, taps } = rig([[view(1)]], 0);
  await expect(ui.tap('YES' as never, { until: { view: 'no_such_view' } })).rejects.toThrow(/no view "no_such_view"/);
  expect(taps()).toBe(0);
});

/** A Ui whose runtime has digikit/debug (`loaded`): the named view ends on the VIEW_CHANGED of the armed observer, the stack is not what it waits on. */
function observed(arrive: number[][]) {
  const order: string[] = [];
  const clock: Clock = { now: async () => 0, pause: async () => {} } as unknown as Clock;
  const input = {
    tap: async () => void order.push('input'),
    button: async () => {},
    turn: async () => {},
  } as unknown as Input;
  const queue = [...arrive];
  const events = {
    until: async (_kind: string, match: (e: { args: number[] }) => boolean) => {
      for (let args = queue.shift(); args; args = queue.shift()) if (match({ args })) return args;
      throw new Error('VIEW_CHANGED of the view did not come');
    },
  };
  const dk = {
    clock,
    info: async () => ({ log_sink: true }),
    viewObserver: async () => ({ supported: true, enabled: true, generation: 7, snapshot: { object: 1, classId: 2 } }),
    setViewObserver: async () => ({}),
  };
  const views = new RuntimeViews(dk as never, 'dn2', async () => events as never);
  const arm = views.arm.bind(views);
  views.arm = async () => (order.push('arm'), arm());
  const stack = async () => [view(1)]; // never changes: a wait on the stack would time out
  const ui = new Ui(
    input,
    clock,
    () => undefined,
    () => {},
    { status: async () => ({}) } as never,
    stack,
    (name) =>
      name === 'settings'
        ? 0x401ec864
        : (() => {
            throw new Error(`no view "${name}"`);
          })(),
    views,
  );
  return { ui, order };
}

test('with the debug module the named view ends on VIEW_CHANGED of that class and this generation, armed before the input', async () => {
  const { ui, order } = observed([
    [10, 11, 1, 0x1234, 7],
    [10, 12, 1, 0x401ec864, 6],
    [12, 12, 1, 0x401ec864, 7],
    [10, 13, 1, 0x401ec864, 7],
  ]);
  await ui.tap('SETTINGS' as never, { until: { view: 'settings' } });
  expect(order).toEqual(['arm', 'input']);
});
