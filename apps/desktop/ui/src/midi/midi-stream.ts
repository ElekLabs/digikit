// The outgoing MIDI of the controller: one queue, sent in order, one message at a time. A knob that moves fast keeps one queued value (the
// latest), and knob values go out at most every `intervalMs`, the last one always; so a drag never queues more than one value per knob. A
// note or a forwarded message is never merged, never moved and never waits. The bytes are dk-session's `MidiOut`, so an NRPN goes out
// complete. Host tests: tests/midi/midi-stream.test.ts.
import { MidiOut, type MidiSink } from '@digi/dk-session';
import { nrpnValue } from '@digi/workbench-core/calibration/steps.ts';
import type { KnobAddress } from './midi-settings';

export const KNOB_INTERVAL_MS = 30;

export type MidiEvent =
  | { kind: 'knob'; knob: number; channel: number; address: KnobAddress; value: number }
  | { kind: 'note'; channel: number; key: number; on: boolean }
  /** A whole message from the input port. */
  | { kind: 'raw'; bytes: number[] };

export const PAD_VELOCITY = 100;

export interface Clock {
  now(): number;
  later(run: () => void, ms: number): () => void;
}
const pageClock: Clock = {
  now: () => performance.now(),
  later(run, ms) {
    const timer = setTimeout(run, ms);
    return () => clearTimeout(timer);
  },
};

export function createMidiStream(options: {
  sink: MidiSink;
  /** A message the target has taken. */
  sent(bytes: Uint8Array): void;
  failed(error: unknown): void;
  /** A send worked again. */
  recovered(): void;
  clock?: Clock;
  intervalMs?: number;
}) {
  const clock = options.clock ?? pageClock;
  const interval = options.intervalMs ?? KNOB_INTERVAL_MS;
  const out = new MidiOut({
    async send(bytes) {
      await options.sink.send(bytes);
      options.sent(bytes);
    },
  });
  let queue: MidiEvent[] = [];
  let sending = false;
  let cancel: (() => void) | undefined;
  let knobsSentAt = -Infinity;

  const emit = (event: MidiEvent): Promise<void> => {
    if (event.kind === 'raw') return out.send(event.bytes);
    if (event.kind === 'note')
      return event.on ? out.note(event.channel, event.key, PAD_VELOCITY) : out.noteOff(event.channel, event.key);
    const { channel, address, value } = event;
    return address.kind === 'cc'
      ? out.cc(channel, address.number, value)
      : out.nrpn(channel, address.msb, address.lsb, nrpnValue(value));
  };

  const flush = async () => {
    cancel?.();
    cancel = undefined;
    sending = true;
    const batch = queue;
    queue = [];
    if (batch.some((e) => e.kind === 'knob')) knobsSentAt = clock.now();
    for (const event of batch) {
      try {
        await emit(event);
        options.recovered();
      } catch (error) {
        options.failed(error);
      }
    }
    sending = false;
    schedule();
  };

  function schedule() {
    if (sending || !queue.length) return;
    const urgent = queue.some((e) => e.kind !== 'knob');
    const wait = urgent ? 0 : knobsSentAt + interval - clock.now();
    if (wait <= 0) void flush();
    else cancel ??= clock.later(() => void flush(), wait);
  }

  /** The queued value of the same knob that no note or forwarded message follows. */
  const mergeable = (event: MidiEvent): number => {
    if (event.kind !== 'knob') return -1;
    for (let i = queue.length - 1; i >= 0; i--) {
      const queued = queue[i]!;
      if (queued.kind !== 'knob') return -1;
      if (
        queued.knob === event.knob &&
        queued.channel === event.channel &&
        JSON.stringify(queued.address) === JSON.stringify(event.address)
      )
        return i;
    }
    return -1;
  };

  return {
    push(event: MidiEvent) {
      const at = mergeable(event);
      if (at < 0) queue.push(event);
      else queue[at] = event;
      schedule();
    },
    /** Forget the knob values not sent yet (the target is gone). Notes stay: a note off must go out. */
    dropKnobs() {
      queue = queue.filter((e) => e.kind !== 'knob');
    },
  };
}

export type MidiStream = ReturnType<typeof createMidiStream>;
