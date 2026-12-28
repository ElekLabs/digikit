import { type Device } from '@digi/test-support';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { guestByte } from '@digi/regression/runtime/pattern-flags.ts';
import { word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * The step locks of the live pattern, read from guest memory (finding 200, "Parameter locks"). DT2 1.17 and DN2 1.12 hold them at the same place in the pattern record: 80 lanes of 0x102 bytes,
 * shared by the tracks. A lane: byte 0 the index in the sound (0xff: free), byte 1 the track (0 based), then one s16 value for each of 128 steps, negative for none.
 * The Syntakt stores its locks in another way and is refused.
 */
/** Where the lock data starts in the pattern record, on both devices: the lanes, and after them the tables of finding 205. */
export const LOCK_DATA = 0x17e50;
const LANE_BYTES = 0x102;
const LANE_COUNT = 80;
const STEPS = 128;

/** The locks of the sound's word `index` on `track` (0 based): the locked steps (0 based) and their values. */
export async function stepLocks(
  rt: TestRuntime,
  device: Device,
  track: number,
  index: number,
): Promise<{ step: number; value: number }[]> {
  if (device === 'st') throw new Error('the Syntakt has no lock lanes');
  const pattern = await word(rt.session, portAnchorAddress(device, FIRMWARE[device], 'cf.sequencer.value.pattern_ptr'));
  const locks: { step: number; value: number }[] = [];
  for (let lane = pattern + LOCK_DATA; lane < pattern + LOCK_DATA + LANE_COUNT * LANE_BYTES; lane += LANE_BYTES) {
    if ((await guestByte(rt, lane)) !== index || (await guestByte(rt, lane + 1)) !== track) continue;
    for (let step = 0; step < STEPS; step++) {
      const at = lane + 2 + 2 * step;
      const value = ((await guestByte(rt, at)) << 8) | (await guestByte(rt, at + 1));
      if (value < 0x8000) locks.push({ step, value });
    }
  }
  return locks;
}
