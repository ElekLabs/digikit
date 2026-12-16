import { expect, test } from 'vitest';
import type { Clock } from '@digi/dk-session';
import type { Input, StackView } from '@digi/test-support';
import { RuntimeViews } from '@digi/test-support/rig/runtime-views';
import { Ui, stackKey } from '../runtime/ui.ts';

const view = (n: number): StackView => ({ view: n, vptr: 0x1000 + n, opaque: 0 });

/** A stack that follows a script: each tap pushes the next stack after `lag` polls (reads). */
function rig(script: StackView[][], lag: number) {
  let now = 0;
  const clock: Clock = { now: async () => now, pause: async (ms: number) => void (now += ms) } as unknown as Clock;
  let stack = script[0]!;
  let step = 0;
  let pending = -1;
  const input = {
    tap: async () => void (pending = lag),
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
  );
  return { ui, clock };
}

test('a view wait ends when the stack changes after the input, not before', async () => {
  const { ui, clock } = rig([[view(1)], [view(2), view(1)]], 3);
  await ui.tap('YES' as never, { until: { stack: (now, before) => stackKey(now) !== stackKey(before) } });
  expect(await clock.now()).toBeGreaterThan(0);
});

test('a view wait fails within its bound when the stack never changes', async () => {
  const { ui } = rig([[view(1)], [view(1)]], 0);
  await expect(
    ui.tap('YES' as never, { until: { stack: (now, before) => stackKey(now) !== stackKey(before), withinMs: 300 } }),
  ).rejects.toThrow();
});

test('a view wait takes a predicate over the stack now and before the input', async () => {
  const { ui } = rig([[view(1)], [view(2), view(1)]], 1);
  await ui.tap('SETTINGS' as never, { until: { stack: (now, before) => now.length === before.length + 1 } });
});

/** A Ui over a scripted event log: the observer is armed before the input and the VIEW_CHANGED events arrive after it. */
function viewRig(device: 'dn2' | 'dt2', arrive: number[][]) {
  const armed: string[] = [];
  const clock: Clock = { now: async () => 0, pause: async () => {} } as unknown as Clock;
  const input = {
    tap: async () => armed.push('input'),
    button: async () => {},
    turn: async () => {},
  } as unknown as Input;
  const queue = [...arrive];
  const events = {
    until: async (kind: string, match: (e: { args: number[] }) => boolean) => {
      expect(kind).toBe('VIEW_CHANGED');
      for (let args = queue.shift(); args; args = queue.shift()) if (match({ args })) return args;
      throw new Error('VIEW_CHANGED of the view did not come');
    },
  };
  const observer = new RuntimeViews(
    {
      info: async () => ({ log_sink: true }),
      viewObserver: async () => ({
        supported: true,
        enabled: true,
        generation: 7,
        snapshot: { object: 1, classId: 2 },
      }),
      setViewObserver: async () => ({}),
      clock,
    } as never,
    device,
  );
  const arm = observer.arm.bind(observer);
  observer.arm = async () => (armed.push('arm'), arm());
  const ui = new Ui(
    input,
    clock,
    () => events as never,
    () => {},
    { status: async () => ({}) } as never,
    undefined,
    observer,
  );
  return { ui, armed };
}

const SETTINGS_DN2 = 0x401ec864;

test('a named view wait arms the observer before the input and ends on VIEW_CHANGED of that class of this generation', async () => {
  const { ui, armed } = viewRig('dn2', [
    [10, 11, 0x1, 0x1234, 7], // another class
    [10, 12, 0x1, SETTINGS_DN2, 6], // the class, an earlier generation
    [12, 12, 0x1, SETTINGS_DN2, 7], // the same object: no new view
    [10, 13, 0x1, SETTINGS_DN2, 7],
  ]);
  await ui.tap('SETTINGS' as never, { until: { view: 'settings' } });
  expect(armed).toEqual(['arm', 'input']);
});

test('a view the device file does not name fails before a key is sent', async () => {
  const { ui, armed } = viewRig('dn2', []);
  await expect(ui.tap('YES' as never, { until: { view: 'no_such_view' } })).rejects.toThrow(/no view "no_such_view"/);
  expect(armed).not.toContain('input');
});
