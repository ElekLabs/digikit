// The requests of the test/knob-user fixture, which the module serves in the UI task.
import type { CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { expect } from 'vitest';

export const WITHIN = { withinMs: 4000, intervalMs: 20 } as const;

export interface Answer {
  done: boolean;
  result: number;
  item: number;
  value: number;
  kit: number;
  label: string;
}

/** One request of the fixture, served in the UI task. */
export function ask(run: CardRig, rt: TestRuntime, op: 'f' | 'l' | 'r' | 's' | 'i' | 'n' | 'm' | 'c' | 't', track: number, item = 0, value = 0): Promise<Answer> {
  return run.usb(rt, async (dk) => {
    const read = async (): Promise<Answer> => {
      const b = Buffer.from((await dk.request(0x0e, Buffer.from('q'))).body);
      const label = b.subarray(17).toString('latin1').split('\0')[0]!;
      return { done: b[0] === 1, result: b.readInt32BE(1), item: b.readUInt32BE(5), value: b.readInt32BE(9), kit: b.readUInt32BE(13), label };
    };
    const body = Buffer.alloc(10);
    body.write(op);
    body[1] = track;
    body.writeUInt32BE(item, 2);
    body.writeInt32BE(value, 6);
    expect((await dk.request(0x0e, body)).status, 'the request is stored').toBe(0);
    return pollUntil(rt.clock, read, (r) => r.done, { ...WITHIN, message: 'the fixture did not serve the request in the UI task' });
  });
}
