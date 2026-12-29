// The forwarded input (apps/desktop/ui/src/midi/midi-input.ts) over a fake host: lost, refused and failed ports, and the notes they held.
import { createRoot, createSignal } from 'solid-js';
import { expect, test, vi } from 'vitest';
import { createMidiInput } from '../../src/midi/midi-input';

function rig() {
  let ports = ['IAC'];
  let openFails = false;
  const calls: string[] = [];
  let answer: ((messages: number[][]) => void) | undefined;
  let fail: ((error: Error) => void) | undefined;
  const delivered: number[][] = [];
  const [chosen, setChosen] = createSignal<string | undefined>();
  const [off, setOff] = createSignal('');
  const [targetPort, setTargetPort] = createSignal('Device');
  const { input, dispose } = createRoot((stop) => ({
    dispose: stop,
    input: createMidiInput({
      host: {
        list: async () => ports,
        async listen(name) {
          calls.push(`listen ${name}`);
          if (openFails) throw new Error('busy');
        },
        async close() {
          calls.push('close');
          fail?.(new Error('closed'));
        },
        recv: () =>
          new Promise((resolve, reject) => {
            answer = resolve;
            fail = reject;
          }),
      },
      chosen,
      off,
      refuse: (name) => (name === targetPort() ? 'is the target' : undefined),
      deliver: (bytes) => delivered.push(bytes),
    }),
  }));
  return {
    input,
    dispose,
    delivered,
    calls,
    setChosen,
    setOff,
    setTargetPort,
    plug: (next: string[]) => (ports = next),
    breakOpen: (on: boolean) => (openFails = on),
    async play(...messages: number[][]) {
      await vi.waitFor(() => expect(answer).toBeDefined());
      const resolve = answer!;
      answer = undefined;
      resolve(messages);
    },
  };
}
const kind = (r: ReturnType<typeof rig>) => vi.waitFor(async () => (await r.input.reconcile(), r.input.state().kind));

test('a port that goes away releases its notes, is shown as missing, and is used again when it is back', async () => {
  const r = rig();
  r.setChosen('IAC');
  await r.input.reconcile();
  expect(r.input.state().kind).toBe('listening');
  await r.play([0x91, 60, 100], [0xb0, 1, 2], [0x91, 62, 100], [0x81, 62, 0]);
  await vi.waitFor(() => expect(r.delivered).toHaveLength(4));
  r.plug([]);
  await r.input.reconcile();
  expect(r.input.state().kind).toBe('missing');
  expect(r.delivered.slice(4)).toEqual([[0x81, 60, 0]]);
  r.plug(['IAC']);
  await r.input.reconcile();
  await r.input.reconcile();
  expect(r.calls.filter((c) => c === 'listen IAC')).toHaveLength(2);
  r.dispose();
});

test('a port that does not open is tried once, not again and again', async () => {
  const r = rig();
  r.breakOpen(true);
  r.setChosen('IAC');
  await r.input.reconcile();
  await r.input.reconcile();
  expect(await kind(r)).toBe('failed');
  expect(r.calls.filter((c) => c === 'listen IAC')).toHaveLength(1);
  r.dispose();
});

test("the target's own port is refused, and nothing is listened to while the panel cannot send", async () => {
  const r = rig();
  r.plug(['IAC', 'Device']);
  r.setChosen('Device');
  await r.input.reconcile();
  expect(r.input.state()).toEqual({ kind: 'refused', reason: 'is the target' });
  r.setOff('paused');
  r.setChosen('IAC');
  await r.input.reconcile();
  expect(r.input.state().kind).toBe('waiting');
  expect(r.calls.filter((c) => c.startsWith('listen'))).toEqual([]);
  r.dispose();
});

test('a port that becomes refused while it is listened to is closed, and its notes end', async () => {
  const r = rig();
  r.plug(['IAC']);
  r.setChosen('IAC');
  await r.input.reconcile();
  await r.play([0x90, 60, 100]);
  await vi.waitFor(() => expect(r.delivered).toHaveLength(1));
  r.setTargetPort('IAC');
  await vi.waitFor(() => expect(r.input.state().kind).toBe('refused'));
  expect(r.delivered.slice(1)).toEqual([[0x80, 60, 0]]);
  r.dispose();
});
