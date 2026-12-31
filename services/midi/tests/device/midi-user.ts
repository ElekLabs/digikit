import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { expect } from 'vitest';

// The requests of the fixture module test/midi-user (src/module.c): it makes the calls of the midi service in the UI task and answers over USB.

export const WITHIN = { withinMs: 4000, intervalMs: 20 } as const;

/** The answer to the last request: its result, and the row last listed. */
export interface Listed {
  done: boolean;
  result: number;
  slot: number;
  state: number;
}

/** `dk_midi_learn` as of the last UI pass. */
export interface LearnState {
  stage: number;
  slot: number;
  serial: number;
  reason: number;
  mapping: { number: number; source: number; target: number; code: number };
  page: number;
}

/** One request of the fixture, served in the UI task; the answer it then holds. */
export function ask(run: CardRig, rt: TestRuntime, body: Buffer): Promise<Listed> {
  return run.usb(rt, async (dk) => {
    const read = async (): Promise<Listed> => {
      const b = Buffer.from((await dk.request(0x0e, Buffer.from('q'))).body);
      return { done: b[0] === 1, result: b.readInt32BE(1), slot: b[25]!, state: b[26]! };
    };
    expect((await dk.request(0x0e, body)).status, 'the request is stored').toBe(0);
    return pollUntil(rt.clock, read, (r) => r.done, { ...WITHIN, message: 'the fixture did not serve the request in the UI task' });
  });
}

/** `dk_midi_row::state`: a message of the source sets the knob now. */
const WORKS = 1;

/** Wait until the mapping in `slot` has its knob (or has it no more): the service's own word for it. */
export function live(run: CardRig, rt: TestRuntime, slot: number, want = true): Promise<Listed> {
  return pollUntil(
    rt.clock,
    () => ask(run, rt, Buffer.from(['l'.charCodeAt(0), slot])),
    (m) => m.result === 1 && m.slot === slot && (m.state === WORKS) === want,
    { ...WITHIN, message: () => `the knob of mapping ${slot} ${want ? 'is there' : 'is gone'}` },
  );
}

export function learnState(run: CardRig, rt: TestRuntime): Promise<LearnState> {
  return run.usb(rt, async (dk) => {
    const b = Buffer.from((await dk.request(0x0e, Buffer.from('g'))).body);
    return {
      stage: b[0]!,
      slot: b[1]!,
      serial: b.readUInt16BE(2),
      reason: b.readInt32BE(4),
      mapping: { number: b.readUInt16BE(8), source: b[10]!, target: b[11]!, code: b.readUInt16BE(14) },
      page: b.readUInt32BE(24),
    };
  });
}
