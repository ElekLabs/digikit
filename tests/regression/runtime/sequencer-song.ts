import { pollUntil, word, type Device } from '@digi/test-support';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { pickSine } from '@digi/regression/runtime/panel-waits.ts';
import type { TestRuntime } from '@digi/regression/test-runtime.ts';

/** The pattern of the sequencer's device tests: `test/sine` on a track with trigs on the grid and a note of its own, so each track is one tone. */
const PATTERN_PTR = 'cf.sequencer.value.pattern_ptr'; // pointer to the live pattern
const TRACK_RECORD = 'cf.sequencer.value.track_record_size'; // the bytes of one track record from the pattern's start (finding 194 section 2)
const TRACK_NOTE = 'cf.sequencer.value.track_note_offset'; // the track's default note in its record
const DRAINED = { drained: true } as const;
const STEP = 'cf.sequencer.value.current_step'; // u8[16], the current step of each track
const WITHIN = { withinMs: 30_000, intervalMs: 100 } as const;

/** Wait on emulated time until the transport, already playing, has wrapped the step of track 1 `bars` times (a step smaller than the one before): `bars` bars played. It returns within `intervalMs` of the wrap, the start of step 1 on the step clock (`current_step`), so a capture started after it is aligned to the steps to that interval. */
export async function playBars(
  rt: TestRuntime,
  bars: number,
  message = `the transport did not play ${bars} bars`,
  intervalMs: number = WITHIN.intervalMs,
): Promise<void> {
  const device = rt.session.options.device as Device;
  const stepAt = portAnchorAddress(device, FIRMWARE[device], STEP);
  let last = -1;
  let wraps = 0;
  await pollUntil(
    rt.clock,
    async () => {
      const step = (await word(rt.session, stepAt)) >>> 24;
      if (step < last) wraps++;
      last = step;
      return wraps;
    },
    (n) => n >= bars,
    { ...WITHIN, intervalMs, message },
  );
}

/** Track `track` (1 based) plays `test/sine` at MIDI `note` on `steps` (1 based): the machine from the SRC list, the trigs from the grid (RECORD, then the trig keys), the note from the track record's default note, set before the trigs. */
export async function programTrack(
  rt: TestRuntime,
  device: Device,
  track: number,
  steps: number[],
  note: number,
): Promise<void> {
  if (track > 1) await rt.ui.tap(`TRIG ${track}`, { until: DRAINED, held: 'TRK' });
  await pickSine(rt); // the position of the first run-time machine on the SRC list is the device's own (`pickSine`)
  // the NOTE encoder of the TRIG page did not move the pitch of the machine: the track's default note is written before the trigs, because each trig takes a note record of its own (6 bytes, `[track, step, note, ...]`) with a copy of the default note when it is placed (finding 194 section 14)
  const declared = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);
  const pattern = await word(rt.session, declared(PATTERN_PTR));
  await rpc(rt.session, 'mem.cf.write', {
    addr: pattern + (track - 1) * declared(TRACK_RECORD) + declared(TRACK_NOTE),
    hex: note.toString(16).padStart(2, '0'),
  });
  await rt.ui.tap('RECORD', { until: DRAINED });
  for (const s of steps) await rt.ui.tap(`TRIG ${s}`, { until: DRAINED });
  await rt.ui.tap('RECORD', { until: DRAINED });
}
