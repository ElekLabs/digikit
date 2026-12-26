import { pollUntil, word, type Device } from '@digi/test-support';
import { FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { guestByte } from '@digi/regression/runtime/pattern-flags.ts';
import { pickSine } from '@digi/regression/runtime/panel-waits.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/** The pattern of the sequencer's device tests: `test/sine` on a track with trigs on the grid and a note of its own, so each track is one tone. */
const PATTERN_PTR = 'cf.sequencer.value.pattern_ptr'; // pointer to the live pattern
const TRACK_RECORD = 'cf.sequencer.value.track_record_size'; // the bytes of one track record from the pattern's start (finding 194 section 2)
const TRACK_NOTE = 'cf.sequencer.value.track_note_offset'; // the track's default note in its record
const DRAINED = { drained: true } as const;
const PATTERN_LENGTH = 'cf.sequencer.value.pattern_length_offset'; // the pattern's length (u16) from its start, in force while the pattern mode byte is 0
const PATTERN_MODE = 'cf.sequencer.value.pattern_mode_offset'; // the pattern's mode byte: 0 = every track takes the pattern's length, else each track its own
const TRACK_LENGTH = 'cf.sequencer.value.track_length_offset'; // the track's own length (u16) from its record's start, in force while the mode byte is not 0 (the Syntakt's default)
const STEP_LIST = 'cf.sequencer.value.step_list_offset'; // the track's step list: its count byte, from the track record's start
const STEP = 'cf.sequencer.value.current_step'; // u8[16], the current step of each track
const WITHIN = { withinMs: 30_000, intervalMs: 100 } as const;

/** Wait on emulated time until the transport, already playing, has wrapped the step of track 1 `bars` times (a step smaller than the one before): `bars` bars played. It returns within `intervalMs` of the wrap, the start of step 1 on the step clock (`current_step`), so a capture started after it is aligned to the steps to that interval. */
export async function playBars(
  rt: TestRuntime,
  bars: number,
  message = `the transport did not play ${bars} bars`,
  intervalMs: number = WITHIN.intervalMs,
): Promise<void> {
  const device = rt.session.options.device;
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

/** Whether each track has its own length: the pattern's mode byte is not 0 (the Syntakt's default). In mode 0 every track takes the pattern's length word. */
export async function lengthPerTrack(rt: TestRuntime, device: Device): Promise<boolean> {
  const pattern = await word(rt.session, portAnchorAddress(device, FIRMWARE[device], PATTERN_PTR));
  return (await guestByte(rt, pattern + portAnchorAddress(device, FIRMWARE[device], PATTERN_MODE))) !== 0;
}

/** The address of the length word (u16) in force for `track` (0 based): the pattern's word in mode 0, else the track's own word at `track_length_offset + track * record_size` (the firmware's wrap rule, finding 196 section 2). The one place of this rule. */
export async function lengthWordAt(rt: TestRuntime, device: Device, track = 0): Promise<number> {
  const declared = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);
  const pattern = await word(rt.session, declared(PATTERN_PTR));
  return (await lengthPerTrack(rt, device))
    ? pattern + track * declared(TRACK_RECORD) + declared(TRACK_LENGTH)
    : pattern + declared(PATTERN_LENGTH);
}

/** The length in steps in force for `track` (0 based), read from the word `lengthWordAt` names. */
export async function patternLength(rt: TestRuntime, device: Device, track = 0): Promise<number> {
  const at = await lengthWordAt(rt, device, track);
  return ((await guestByte(rt, at)) << 8) | (await guestByte(rt, at + 1));
}

/** The pattern plays `steps` steps a pass: the length word in force for `track` (0 based; see `lengthWordAt`: the pattern's word in mode 0, where every track takes it, else that track's own) is written. The rule applies from the next tick, so a later wait on the step clock (`playBars`) sees the new length. No key sequence is used: the length is a user setting whose keys no test here has proven, so pattern memory is written as `programTrack` writes the note. The write is read back before it returns. */
export async function setPatternLength(rt: TestRuntime, device: Device, steps: number, track = 0): Promise<void> {
  const lengthAt = await lengthWordAt(rt, device, track);
  await rpc(rt.session, 'mem.cf.write', { addr: lengthAt, hex: steps.toString(16).padStart(4, '0') });
  if ((await patternLength(rt, device, track)) !== steps)
    throw new Error(`the pattern length did not read back as ${steps}`);
}

/**
 * Every one of the first `tracks` tracks plays `steps` steps a pass by its own length word: the words first, then the mode byte (finding 196: with a mode byte that is not 0 the wrap code takes the
 * track's own word). From then on `setPatternLength` for one track leaves the others alone. A step takes an eighth of a second at 120 BPM, so a test that waits for passes keeps them short.
 */
export async function setTrackLengths(rt: TestRuntime, device: Device, tracks: number, steps: number): Promise<void> {
  const declared = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);
  const pattern = await word(rt.session, declared(PATTERN_PTR));
  for (let track = 0; track < tracks; track++)
    await rpc(rt.session, 'mem.cf.write', {
      addr: pattern + track * declared(TRACK_RECORD) + declared(TRACK_LENGTH),
      hex: steps.toString(16).padStart(4, '0'),
    });
  await rpc(rt.session, 'mem.cf.write', { addr: pattern + declared(PATTERN_MODE), hex: '01' });
  for (let track = 0; track < tracks; track++)
    if ((await patternLength(rt, device, track)) !== steps)
      throw new Error(`the length of track ${track + 1} did not read back as ${steps}`);
}

/** Track `track` (1 based) plays its first `count` steps as the step list: count byte, then the identity list as s16 (the layout of finding 196 section 5), written from task context as the list is followed there. The pass then wraps at `count` while the step the trig builder gets runs to the track length. Each byte is read back before it returns. Pattern activation zeroes the count, so call it after the pattern is the one that plays. */
export async function setStepList(rt: TestRuntime, device: Device, track: number, count: number): Promise<void> {
  const declared = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);
  const pattern = await word(rt.session, declared(PATTERN_PTR));
  const countAt = pattern + (track - 1) * declared(TRACK_RECORD) + declared(STEP_LIST);
  const list = Array.from({ length: count }, (_, i) => i.toString(16).padStart(4, '0')).join('');
  await rpc(rt.session, 'mem.cf.write', { addr: countAt, hex: count.toString(16).padStart(2, '0') + list });
  const written = await word(rt.session, countAt - (countAt % 4));
  if (((written >>> ((3 - (countAt % 4)) * 8)) & 0xff) !== count)
    throw new Error(`the step list count did not read back as ${count}`);
}
