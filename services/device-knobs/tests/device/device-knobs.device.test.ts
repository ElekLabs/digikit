import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { soundWord } from '@digi/regression/runtime/machine-list.ts';
import { panelLedIndex } from '@digi/regression/runtime/device-data.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

// The knobs service over the firmware: the parameter calls read and set a knob of the device's own sound. test/knob-user makes the calls.

/**
 * The filter frequency of the sound as each device starts: the name of the knob (owner and place of its stock row, the low 16 bits of its item number) and its place
 * in the sound, both read from the parameter table of the image (finding 252).
 */
const CUTOFF = {
  dt2: { item: (7 << 8) | 36, place: 36 },
  dn2: { item: (5 << 8) | 67, place: 67 },
  st: { item: (47 << 8) | 28, place: 28 },
} as const;
/** The destination and the waveform of each LFO of a track, by the names of the knobs as `CUTOFF` gives one: the Syntakt's digital tracks have two LFOs. */
const LFO_CHOICES = {
  dt2: [[28, 4, 5], [29, 12, 13], [30, 20, 21]],
  dn2: [[26, 4, 5], [27, 12, 13], [28, 20, 21]],
  st: [[59, 4, 5], [60, 12, 13]],
} as const;
/** `DK_PARAM_INFO_CHOICE` (`dk/platform/parameters.h`). */
const CHOICE = 4;
/** The knob value times 256 that the test sets. */
const SET = 33 << 8;
/** The value of a dark LED. */
const LED_OFF = 0x01;
const WITHIN = { withinMs: 4000, intervalMs: 20 } as const;

interface Answer {
  done: boolean;
  result: number;
  item: number;
  value: number;
  kit: number;
  label: string;
}

/** One request of the fixture, served in the UI task. */
function ask(run: CardRig, rt: TestRuntime, op: 'f' | 'l' | 'r' | 's' | 'i' | 'n' | 'm', track: number, item = 0, value = 0): Promise<Answer> {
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

cardRigs(
  'a knob of the device is a parameter',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    // the module list names no service: the call of the fixture is what loads it
    const spec = () => {
      const modules = ['digikit/debug', 'test/knob-user'];
      return { modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: 300 };
    };

    test('a module reads and sets the filter frequency of a track, and no other track or list changes', async () => {
      const rt = await run.load('device-knobs', spec());
      const { item: name, place } = CUTOFF[run.device];
      const word = (track: number) => soundWord(rt, run.device, track, place);

      const first = await ask(run, rt, 'f', 0);
      expect(first.result, 'the first knob of track 1').toBe(0);
      expect(first.kit, 'the live kit').not.toBe(0);
      const { item } = await ask(run, rt, 'l', 0, name);

      const before = await word(1);
      const read = await ask(run, rt, 'r', 0, item);
      expect([read.result, read.value, read.label], 'the frequency of the sound').toEqual([0, before, 'Filter Frequency']);

      const other = await word(2);
      const mark = await ask(run, rt, 'm', 0);
      expect(mark.result, 'the mark of the sound of track 1').toBe(0);
      expect((await ask(run, rt, 'm', 1)).value, 'the sound of track 2 has another name').not.toBe(mark.value);
      expect((await ask(run, rt, 's', 0, item, SET)).result).toBe(0);
      await pollUntil(rt.clock, () => word(1), (w) => w === SET, { ...WITHIN, message: () => 'the sound of track 1 holds the value' });
      expect((await ask(run, rt, 'm', 0)).value, 'a knob does not make another sound').toBe(mark.value);
      expect(await word(2), 'track 2').toBe(other);

      // the analog tracks of the Syntakt are never named
      const analog = run.device === 'st' ? (await ask(run, rt, 'f', 8)).result : -1;
      expect(analog, 'an analog track').toBeLessThan(0);
      expect((await ask(run, rt, 'n', 0)).value, 'knobs of the device in the list of the modules').toBe(0);
      await rt.session.expectNoFault('device-knobs');
    });

    test('every LFO destination and waveform is a choice, and the filter frequency is a number', async () => {
      const rt = await run.load('device-knobs-choices', spec());
      const info = async (name: number) => {
        const { item } = await ask(run, rt, 'l', 0, name);
        const answer = await ask(run, rt, 'i', 0, item);
        expect(answer.result, `knob ${name.toString(16)}`).toBe(0);
        return { label: answer.label, choice: (answer.value & CHOICE) !== 0 };
      };
      for (const [lfo, [owner, destination, waveform]] of LFO_CHOICES[run.device].entries()) {
        expect(await info((owner << 8) | destination)).toEqual({ label: `LFO${lfo + 1} Destination`, choice: true });
        expect(await info((owner << 8) | waveform)).toEqual({ label: `LFO${lfo + 1} Waveform`, choice: true });
      }
      expect(await info(CUTOFF[run.device].item)).toEqual({ label: 'Filter Frequency', choice: false });
      await rt.session.expectNoFault('device-knobs');
    });

    // the Syntakt's panel is not driven here: the same accessors give the kit on all three
    test.skipIf(run.device === 'st')('the number of the kit is that of the sound that the calls read, also while a pattern switch waits', async () => {
      const rt = await run.load('device-knobs-switch', spec());
      const { item: name } = CUTOFF[run.device];
      const { item } = await ask(run, rt, 'l', 0, name);
      const read = () => ask(run, rt, 'r', 0, item);
      const led = async (key: string) => {
        const at = 2 * panelLedIndex(run.device, key);
        return parseInt((await rt.session.leds()).leds.slice(at, at + 2), 16);
      };
      /** A lit LED of the key `name`. */
      const lit = (key: string) => ({ state: () => led(key), done: (v: number) => v !== LED_OFF, what: `${key} lit` });
      const choose = async (pattern: 1 | 2, until: { state: () => Promise<number>; done: (v: number) => boolean; what: string }) => {
        await rt.ui.tap('PTN', { until: lit('PTN') });
        await rt.ui.tap(`TRIG ${pattern}`, { until });
      };
      /** A pattern chosen while stopped: its kit is the active one at once. */
      const switchTo = async (pattern: 1 | 2) => {
        const before = (await read()).kit;
        await choose(pattern, { state: async () => (await read()).kit, done: (kit) => kit !== before, what: 'another kit is active' });
      };
      const of = async (kit: number) => pollUntil(rt.clock, read, (r) => r.kit === kit, { ...WITHIN, message: 'the kit did not become active' });

      const one = (await read()).kit;
      expect((await ask(run, rt, 's', 0, item, SET)).result).toBe(0);
      await switchTo(2);
      const two = (await read()).kit;
      expect((await ask(run, rt, 's', 0, item, SET + 0x100)).result).toBe(0);
      await switchTo(1);
      expect((await of(one)).value, 'pattern 1').toBe(SET);

      await rt.ui.tap('PLAY', { until: lit('PLAY') });
      // queued while the transport runs: the kit changes at the end of the pattern
      await choose(2, lit('PLAY'));
      const seen: [number, number][] = [];
      await pollUntil(
        rt.clock,
        async () => {
          const r = await read();
          seen.push([r.kit, r.value]);
          return r;
        },
        (r) => r.kit === two,
        { ...WITHIN, message: 'the queued pattern did not come' },
      );
      for (const [kit, value] of seen) expect([kit, value], 'the number and the value are of one kit').toEqual([kit, kit === one ? SET : SET + 0x100]);
      await rt.session.expectNoFault('device-knobs');
    });
  },
);
