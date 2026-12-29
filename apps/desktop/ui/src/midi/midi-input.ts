// The computer's MIDI input that is forwarded to the selected target. One verb, `reconcile`, brings the open port to what is chosen, listed
// and allowed; it is safe to repeat. A port that goes away is shown and waits; a port that failed to open is not tried again until it left
// the list or the choice changed. Notes the port left held are released when it closes. Host tests: tests/midi/midi-input.test.ts.
import { createEffect, createSignal, on, onCleanup, untrack, type Accessor } from 'solid-js';
import type { MidiInputHost } from '@digi/workbench-core/host/host.ts';
import { errorText } from '@digi/error-text';

const LIST_MS = 1500;
const RECV_MS = 500;

export type InputState =
  | { kind: 'panel' }
  | { kind: 'waiting' }
  | { kind: 'listening' }
  | { kind: 'missing' }
  | { kind: 'refused'; reason: string }
  | { kind: 'failed'; reason: string };

export function createMidiInput(options: {
  host: MidiInputHost;
  chosen: Accessor<string | undefined>;
  off: Accessor<string>;
  /** Why the port `name` is not for this panel; undefined when it is. */
  refuse(name: string): string | undefined;
  deliver(bytes: number[]): void;
}) {
  const { host, chosen, off, refuse, deliver } = options;
  const [ports, setPorts] = createSignal<readonly string[]>([]);
  const [state, setState] = createSignal<InputState>({ kind: 'panel' });
  const held = new Map<number, number[]>();
  let open: string | undefined;
  let failure: { port: string; reason: string } | undefined;
  /** Raised at each open and close: a receive loop of an older one ends. */
  let generation = 0;
  let running: Promise<void> | undefined;
  let again = false;
  let disposed = false;

  const forward = (bytes: number[]) => {
    const [status = 0, note = 0, velocity = 0] = bytes;
    const at = ((status & 0x0f) << 7) | note;
    if ((status & 0xf0) === 0x90 && velocity > 0) held.set(at, [0x80 | (status & 0x0f), note, 0]);
    else if ((status & 0xf0) === 0x80 || (status & 0xf0) === 0x90) held.delete(at);
    deliver(bytes);
  };

  const shut = () => {
    generation++;
    open = undefined;
    for (const noteOff of held.values()) deliver(noteOff);
    held.clear();
  };

  const receive = async (port: string, mine: number) => {
    try {
      while (mine === generation) {
        const messages = await host.recv(RECV_MS);
        if (mine === generation && !off()) messages.forEach(forward);
      }
    } catch (error) {
      if (mine !== generation) return;
      failure = { port, reason: errorText(error) };
      void reconcile();
    }
  };

  const step = async () => {
    const list = await host.list();
    setPorts(list);
    const want = disposed ? undefined : untrack(chosen);
    if (failure && (failure.port !== want || !list.includes(failure.port))) failure = undefined;
    const reason = want === undefined ? undefined : refuse(want);
    let next: InputState = { kind: 'panel' };
    if (want !== undefined) {
      if (reason !== undefined) next = { kind: 'refused', reason };
      else if (!list.includes(want)) next = { kind: 'missing' };
      else if (failure) next = { kind: 'failed', reason: failure.reason };
      else next = untrack(off) ? { kind: 'waiting' } : { kind: 'listening' };
    }
    const target = next.kind === 'listening' ? want : undefined;
    if (open !== target) {
      const had = open !== undefined;
      shut();
      if (had || failure) await host.close();
      if (target !== undefined) {
        try {
          await host.listen(target);
          open = target;
          void receive(target, generation);
        } catch (error) {
          failure = { port: target, reason: errorText(error) };
          next = { kind: 'failed', reason: failure.reason };
        }
      }
    }
    setState(next);
  };

  function reconcile(): Promise<void> {
    if (running) {
      again = true;
      return running;
    }
    running = step()
      .catch((error: unknown) => {
        shut();
        setState({ kind: 'failed', reason: errorText(error) });
      })
      .then(() => {
        running = undefined;
        if (!again) return;
        again = false;
        return reconcile();
      });
    return running;
  }

  let watchers = 0;
  let timer: ReturnType<typeof setInterval> | undefined;
  // the list is read only while someone needs it: a port is chosen, or the panel shows
  const poll = () => {
    const needed = !disposed && (watchers > 0 || untrack(chosen) !== undefined);
    if (needed && !timer) timer = setInterval(() => void reconcile(), LIST_MS);
    else if (!needed && timer) {
      clearInterval(timer);
      timer = undefined;
    }
  };
  createEffect(
    on([chosen, () => !!off(), () => refuse(chosen() ?? '')], ([name], before) => {
      poll();
      if (name !== undefined || before?.[0] !== undefined) void reconcile();
    }),
  );
  onCleanup(() => {
    disposed = true;
    shut();
    poll();
    void host.close().catch(() => {});
  });

  return {
    ports,
    state,
    reconcile,
    refusal: refuse,
    /** Keep the list of ports fresh until the returned call. */
    watch(): () => void {
      watchers++;
      poll();
      void reconcile();
      return () => {
        watchers--;
        poll();
      };
    },
  };
}

export type MidiInput = ReturnType<typeof createMidiInput>;
