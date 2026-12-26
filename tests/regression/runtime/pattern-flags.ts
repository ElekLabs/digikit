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
const PROJECT_PTR = 'cf.project.value.project_ptr';
/** The project's settings value record: the settings are at the project + 0x30, the record at settings + 0x10, the selected track (0 based) is the word at record + 8 (finding 212). */
const SETTINGS = 0x30;
const RECORD = 0x10;
const SELECTED_TRACK = 8;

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

/** The selected track (0 based), read from the project's settings record in guest memory. */
export async function selectedTrack(rt: TestRuntime, device: Device): Promise<number> {
  const project = await word(rt.session, portAnchorAddress(device, FIRMWARE[device], PROJECT_PTR));
  return word(rt.session, (await word(rt.session, project + SETTINGS + RECORD)) + SELECTED_TRACK);
}

/** The first eight tracks (0 based) play the device's own digital sound on every device: the others are MIDI (DT2, DN2) or analog (Syntakt, finding 143), and a test leaves those alone. */
const SOUND_TRACKS = [0, 1, 2, 3, 4, 5, 6, 7] as const;

/**
 * Select the first of `SOUND_TRACKS` whose steps `steps` (0 based) hold no trig, with TRK + its trig key, and return it (0 based). A panel trig press toggles, and a device's
 * default pattern holds trigs of its own (the Syntakt's track 1 has them on steps 0 and 3), so a test that places trigs on chosen steps selects the track it uses itself and does not rely on the track the boot starts on.
 */
export async function selectTrackFreeAt(rt: TestRuntime, device: Device, steps: number[]): Promise<number> {
  const last = Math.max(...steps) + 1;
  for (const track of SOUND_TRACKS) {
    const words = await patternFlags(rt, device, track, undefined, last);
    if (steps.some((s) => hasTrig(words[s]!))) continue;
    await rt.ui.tap(`TRIG ${track + 1}`, {
      until: {
        state: () => selectedTrack(rt, device),
        done: (now) => now === track,
        what: `track ${track + 1} selected`,
      },
      held: 'TRK',
    });
    return track;
  }
  throw new Error(`no sound track of ${device} is free at steps ${steps.join(', ')}`);
}
