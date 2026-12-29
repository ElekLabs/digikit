// Record Elektron's own machines and effects while a knob moves, on the emulator, for the level-3 reference of the DSP tests:
// `node tools/devtools/stock-reference/record.ts --out DIR --dsp-motion BIN [--device dt2,dn2] [--knob NAME,...]`.
// Each knob gets a fresh emulator and a folder per way of moving it, with `capture.json` for `dsp-motion --judge`.
// The captures are sound of the stock firmware: keep them under out/ and never commit them.
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';
import { FIRMWARE } from '../../../packages/test-support/src/emulator/devices.ts';
import type { Device } from '../../../packages/test-support/src/firmware-inputs.ts';
import { deviceProfile } from '../../../tests/regression/runtime/device-data.ts';
import { Bench, type How, type Recorded } from './bench.ts';
import { rigCourse, type Course } from './course.ts';
import { SAMPLE_KNOBS, SYNTH_KNOBS, type Knob } from './knobs.ts';
import { FIRST_WRAP_MS, loadTone, TONE } from './tone.ts';

const slug = (text: string) => text.replaceAll(/[^A-Za-z0-9]+/g, '-');

/** A capability, not a device name, says whether the source is a sample. */
const samples = (device: Device) => deviceProfile(device).capabilities.card === 'path-fs';

async function recordKnob(device: Device, knob: Knob, course: Course, out: string): Promise<string> {
  const bench = await Bench.open(device, path.join(out, 'run', `${device}-${slug(knob.name)}`));
  try {
    if (samples(device)) await loadTone(bench);
    await bench.choose(knob);
    const midi = await bench.follows(knob);
    await bench.rewind(knob);
    const ways: How[] = midi ? ['knob', 'midi'] : ['knob'];
    const done: string[] = [];
    for (const how of ways) {
      const dir = path.join(out, `${device}-${slug(knob.name)}-${how}`);
      fs.mkdirSync(dir, { recursive: true });
      await bench.rewind(knob);
      if (how === 'midi') await bench.control(knob.cc!, 0);
      const wraps = samples(device) ? [1 + FIRST_WRAP_MS] : [];
      const moved: Recorded = await bench.take(knob, how, course, path.join(dir, 'moving.wav'), wraps);
      const capture = {
        device: `${device} ${FIRMWARE[device]}`,
        knob: knob.name,
        how,
        stimulus: samples(device) ? TONE : 'FM machine, initial sound, note',
        pitch: knob.pitch ?? false,
        struck: knob.struck ?? false,
        ...moved,
      };
      fs.writeFileSync(path.join(dir, 'capture.json'), JSON.stringify(capture));
      const reached = moved.positions.length
        ? `${Math.min(...moved.positions).toFixed(2)}..${Math.max(...moved.positions).toFixed(2)}`
        : 'value not read';
      done.push(`${how} ${reached}`);
    }
    return done.join(', ');
  } finally {
    await bench.close();
  }
}

const { values } = parseArgs({
  options: {
    out: { type: 'string' },
    'dsp-motion': { type: 'string' },
    device: { type: 'string', default: 'dt2,dn2' },
    knob: { type: 'string' },
  },
});
if (!values.out || !values['dsp-motion']) throw new Error('record.ts needs --out DIR and --dsp-motion BIN');
const out = path.resolve(values.out);
const course = rigCourse(path.resolve(values['dsp-motion']));
const only = values.knob?.split(',');
let failed = 0;
for (const device of values.device.split(',') as Device[]) {
  for (const knob of samples(device) ? SAMPLE_KNOBS : SYNTH_KNOBS) {
    if (only && !only.includes(knob.name)) continue;
    const started = Date.now();
    try {
      const done = await recordKnob(device, knob, course, out);
      console.log(`record: ${device} ${knob.name}: ${done} (${((Date.now() - started) / 1000).toFixed(0)} s)`);
    } catch (error) {
      failed++;
      console.log(
        `record: ${device} ${knob.name}: FAILED ${error instanceof Error ? error.message.split('\n')[0] : String(error)}`,
      );
    }
  }
}
process.exit(failed ? 1 : 0);
