// The outgoing MIDI of the desktop's MIDI Controller, whatever the target is: one queue, sent in order. All that waits goes out in one call, so a slow receiver
// makes the calls longer and not more. A continuous value (a knob, a CC, pitch bend, pressure) that still waits is replaced by a newer one
// of the same kind, number and channel when only other continuous values stand between them; a note, an NRPN part and every other message
// keep their place. Knob values go out at most every `intervalMs`, the last one always. The bytes of a knob and a pad are dk-session's
// `MidiOut`, so an NRPN goes out complete. It lives below the app so that the device test drives the same object against the firmware.
// Host tests: tests/midi-stream.test.ts.
import { MidiOut } from '@digi/dk-session';
import { nrpnValue } from '../calibration/steps.ts';
import { createParameterSelection } from './parameter-selection.ts';

export const KNOB_INTERVAL_MS = 30;

export type KnobAddress = { kind: 'cc'; number: number } | { kind: 'nrpn'; msb: number; lsb: number };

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
export const pageClock: Clock = {
  now: () => performance.now(),
  later(run, ms) {
    const timer = setTimeout(run, ms);
    return () => clearTimeout(timer);
  },
};

/** Data entry, the parameter selections, the switch pedals and the channel mode messages: each one counts, so none replaces another. */
const discreteCc = (number: number) =>
  number === 6 || number === 38 || (number >= 64 && number <= 69) || (number >= 96 && number <= 101) || number >= 120;

/** What a newer message may replace: the same continuous value. None for a message that keeps its place. */
function continuous([status = 0, one = 0]: readonly number[]): string | undefined {
  switch (status & 0xf0) {
    case 0xa0:
      return `${status}:${one}`;
    case 0xb0:
      return discreteCc(one) ? undefined : `${status}:${one}`;
    case 0xd0:
    case 0xe0:
      return `${status}`;
  }
  return undefined;
}

interface Queued {
  event: MidiEvent;
  /** Which value this is, to replace it with a newer one; none: it keeps its place. */
  value?: string;
  /** Other values may not be merged across it. */
  barrier: boolean;
}

function queued(event: MidiEvent): Queued {
  if (event.kind === 'note') return { event, barrier: true };
  if (event.kind === 'raw') {
    const value = continuous(event.bytes);
    return { event, value, barrier: value === undefined };
  }
  const { channel, address } = event;
  // an NRPN is several messages: a newer value of the same NRPN replaces it, nothing else passes it
  if (address.kind === 'nrpn') return { event, value: `nrpn:${channel}:${address.msb}:${address.lsb}`, barrier: true };
  const value = continuous([0xb0 | (channel - 1), address.number]);
  return { event, value, barrier: value === undefined };
}

/** Where the stream's messages go: a connected target (transfer/target-midi.ts). */
export interface MidiStreamSink {
  /** Whole messages, in order; ends when they are taken. `false`: the target takes none now, and they are gone. */
  send(messages: readonly Uint8Array[]): Promise<boolean | void>;
}

export function createMidiStream(options: {
  sink: MidiStreamSink;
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
  const selection = createParameterSelection();
  let queue: Queued[] = [];
  let sending = false;
  let cancel: (() => void) | undefined;
  let knobsSentAt = -Infinity;

  /** The whole messages that `events` are, in order. */
  const messagesOf = async (events: readonly MidiEvent[]) => {
    const messages: number[][] = [];
    const out = new MidiOut({
      async send(bytes) {
        messages.push([...bytes]);
      },
    });
    for (const event of events) {
      const from = messages.length;
      try {
        if (event.kind === 'raw') await out.send(event.bytes);
        else if (event.kind === 'note') {
          if (event.on) await out.note(event.channel, event.key, PAD_VELOCITY);
          else await out.noteOff(event.channel, event.key);
        } else {
          const { channel, address, value } = event;
          if (address.kind === 'cc') await out.cc(channel, address.number, value);
          else await out.nrpn(channel, address.msb, address.lsb, nrpnValue(value));
        }
      } catch (error) {
        options.failed(error);
        continue;
      }
      messages.push(...messages.splice(from).flatMap((m) => selection.pass(m, event.kind === 'raw')));
    }
    return messages;
  };

  const flush = async () => {
    cancel?.();
    cancel = undefined;
    sending = true;
    const batch = queue.map((q) => q.event);
    queue = [];
    if (batch.some((e) => e.kind === 'knob')) knobsSentAt = clock.now();
    const messages = await messagesOf(batch);
    if (messages.length) {
      const whole = messages.map((m) => Uint8Array.from(m));
      try {
        if ((await options.sink.send(whole)) === false) selection.forgetSent();
        else {
          whole.forEach((m) => options.sent(m));
          options.recovered();
        }
      } catch (error) {
        selection.forgetSent();
        options.failed(error);
      }
    }
    sending = false;
    schedule();
  };

  function schedule() {
    if (sending || !queue.length) return;
    const urgent = queue.some((q) => q.event.kind !== 'knob');
    const wait = urgent ? 0 : knobsSentAt + interval - clock.now();
    if (wait <= 0) void flush();
    else cancel ??= clock.later(() => void flush(), wait);
  }

  /** Where the waiting value that `next` replaces stands; -1: none. */
  const replaced = (next: Queued): number => {
    if (next.value === undefined) return -1;
    for (let i = queue.length - 1; i >= 0; i--) {
      const waiting = queue[i]!;
      if (waiting.value === next.value) return i;
      if (next.barrier || waiting.barrier) return -1;
    }
    return -1;
  };

  return {
    push(event: MidiEvent) {
      const next = queued(event);
      const at = replaced(next);
      if (at < 0) queue.push(next);
      else queue[at] = next;
      schedule();
    },
    /** Forget what waits (nothing can be sent now; nothing is sent later). The notes that sound are ended by the target's MIDI. */
    clear() {
      queue = [];
      selection.forgetSent();
    },
  };
}

export type MidiStream = ReturnType<typeof createMidiStream>;
