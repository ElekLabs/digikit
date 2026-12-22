import { word, type Device } from '@digi/test-support';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * The step flag words of a track as the tick reads them (finding 213 sections 3 and 7): the record of a track starts at `pattern_ptr + track * track_record_size`, and the flag word of a step is the u16 at
 * `2 * step`: bit 0 the trig, 0x7801 with none of 0x780 the muted trig of the firmware's mute setter. Read from guest memory, so a test sees the pattern that the firmware's setters wrote.
 */
const PATTERN_PTR = 'cf.sequencer.value.pattern_ptr';
const RECORD_SIZE = 'cf.sequencer.value.track_record_size';

/** The byte at `addr` of guest memory. */
export const guestByte = async (rt: TestRuntime, addr: number): Promise<number> =>
  ((await word(rt.session, addr - (addr % 4))) >>> ((3 - (addr % 4)) * 8)) & 0xff;

/** The flag words of steps 0 to `steps - 1` of `track` (0 based) in `pattern` (the pointer the tick reads when omitted). */
export async function patternFlags(
  rt: TestRuntime,
  device: Device,
  track: number,
  pattern?: number,
  steps = 64,
): Promise<number[]> {
  const at = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);
  const base = (pattern ?? (await word(rt.session, at(PATTERN_PTR)))) + track * at(RECORD_SIZE);
  const words: number[] = [];
  for (let s = 0; s < steps; s++)
    words.push(((await guestByte(rt, base + 2 * s)) << 8) | (await guestByte(rt, base + 2 * s + 1)));
  return words;
}

/** The step carries a trig (muted or not). */
export const hasTrig = (w: number): boolean => (w & 1) === 1;
/** The step carries a muted trig. */
export const isMuted = (w: number): boolean => hasTrig(w) && (w & 0x780) === 0 && (w & 0x7800) === 0x7800;
