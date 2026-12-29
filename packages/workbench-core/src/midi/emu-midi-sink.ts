// The emulator's `midi.usb.in` as the stream's sink: a send ends when the firmware has taken the bytes, so what comes meanwhile waits in the
// stream, where it is merged, and not in the emulator's queue, which would grow without a bound while the emulator runs slower than the
// controller sends. Tested in tests/midi-stream.test.ts.
import { emuMidiSink, type EmuRpcCall, type MidiSink } from '@digi/dk-session';
import { pageClock, type Clock } from './midi-stream.ts';

export const TAKEN_POLL_MS = 2;
/** Readings of a queue that is not empty before the send ends anyway: a paused emulator or a long upload must not stop the stream. */
export const TAKEN_POLLS = 100;

export function createEmuMidiSink(call: EmuRpcCall, clock: Clock = pageClock): MidiSink {
  const sink = emuMidiSink(call);
  return {
    async send(bytes) {
      await sink.send(bytes);
      for (let poll = 0; poll < TAKEN_POLLS; poll++) {
        // empty bytes queue nothing and answer the length of the queue
        const { queued } = await call<{ queued: number }>('midi.usb.in', { bytes: '' });
        if (queued === 0) return;
        await new Promise<void>((resolve) => clock.later(resolve, TAKEN_POLL_MS));
      }
    },
  };
}
