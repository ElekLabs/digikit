import { hasDsp, pollUntil, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { devicesOf, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress, portHasAnchor } from '@digi/regression/runtime/device-data.ts';
import { bootInfoLoaded } from '@digi/regression/runtime/guest-mailbox.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the length the service reads from the live pattern against where the firmware's step counter wraps; the fields and the choice of the record are unit tests of the crate, the step counter and the answer before the first play are what only the firmware shows",
  devices: { where: 'capabilities.dsp', is: 'peer' },
  dsp: 'zero',
  modules: ['test/sequencer-skip', 'core/services/sequencer'],
  sources: ['sdk/decl/imports/sequencer.toml', 'sdk/decl/services/sequencer.toml'],
});

/**
 * What only the firmware shows: the track length the sequencer service reports (`dk_sequencer_track_length`) is the length at which the firmware wraps the track, and the service answers it before
 * the transport has ever played (the previous pattern is not there yet and the track's flag is 0: the live pattern answers, finding 196 section 15). The fixture `test/sequencer-skip` asks for the
 * length of track 1 in each UI pass and keeps each new answer in the runtime's log ring, which is read from guest memory (the zero-DSP Syntakt image has no log protocol). The test reads the answer
 * before PLAY, sets the length word the firmware reads for track 1 to 12 and reads the new answer, then plays: the firmware's step counter of track 1 reaches step 11 and wraps to 0 without ever reaching 12. No sound is
 * asserted. The fields, the choice of the pattern record and the odd addresses are unit tests of the crate (`pattern_record`). Waits are on log events and emulated time.
 */
const FIXTURE = 'test/sequencer-skip';
const SITE = 'cf.sequencer.site.isr_build_trig_call';
const STEP = 'cf.sequencer.value.current_step'; // u8[16], the current step of each track
const LENGTH = 12;
const PASSES = 2;
const DRAINED = { drained: true } as const;
const ALIGN_MS = 5;
/** The text of a log event's message words, big-endian bytes up to the first NUL. */
const wordsText = (words: number[]) => {
  const bytes = words.flatMap((w) => [w >>> 24, (w >>> 16) & 0xff, (w >>> 8) & 0xff, w & 0xff]);
  const end = bytes.indexOf(0);
  return String.fromCharCode(...(end < 0 ? bytes : bytes.slice(0, end)));
};

cardRigs('sequencer: the track length of the service is where the firmware wraps', { devices: devicesOf((d) => portHasAnchor(d, FIRMWARE[d], SITE) && !hasDsp(d)), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('the service answers the pattern length before the first play, and a length of 12 is the length and the length at which the step counter of track 1 wraps', async () => {
    const rt = await h.load('sequencer-length', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
    const loaded = await bootInfoLoaded(rt.session, h.plan, 1);
    expect(loaded.results.slice(0, 1), 'the fixture loads').toEqual([0]);
    const events = await ringWatch(rt, h.plan, { fromBoot: true });
    // the answers, in the order the fixture kept them: "length" with the steps, or "refused" with a status
    const answer = async (match: (steps: number) => boolean = () => true) => {
      const e = await events.next('MOD_LOG', (x) => ['length', 'refused'].includes(wordsText(x.args.slice(0, 4))) && (wordsText(x.args.slice(0, 4)) === 'refused' || match(x.args[4]!)), 30_000);
      return { text: wordsText(e.args.slice(0, 4)), value: e.args[4]! };
    };

    // The firmware's rule for the length of track 1 (index 0): the track's own word when the pattern's mode byte is non-zero, else the pattern's word. Syntakt boots in mode 1 with 64 (measured).
    const declared = (name: string) => portAnchorAddress(h.device, FIRMWARE[h.device], name);
    const pattern = await word(rt.session, declared('cf.sequencer.value.pattern_ptr'));
    const byte = async (at: number) => ((await word(rt.session, at - (at % 4))) >>> ((3 - (at % 4)) * 8)) & 0xff;
    const mode = await byte(pattern + declared('cf.sequencer.value.pattern_mode_offset'));
    const lengthAt = pattern + declared(mode !== 0 ? 'cf.sequencer.value.track_length_offset' : 'cf.sequencer.value.pattern_length_offset');
    const held = ((await byte(lengthAt)) << 8) | (await byte(lengthAt + 1));
    expect(await answer(), 'before the first play the service answers the length the firmware holds').toEqual({ text: 'length', value: held });
    await rpc(rt.session, 'mem.cf.write', { addr: lengthAt, hex: LENGTH.toString(16).padStart(4, '0') });
    expect(await answer(), 'the answer follows the length word the firmware reads').toEqual({ text: 'length', value: LENGTH });

    const stepAt = portAnchorAddress(h.device, FIRMWARE[h.device], STEP);
    await rt.ui.tap('PLAY', { until: DRAINED });
    let last = -1;
    let highest = 0;
    let wraps = 0;
    await pollUntil(
      rt.clock,
      async () => {
        const step = (await word(rt.session, stepAt)) >>> 24;
        if (step < last) wraps++;
        last = step;
        highest = Math.max(highest, step);
        return wraps;
      },
      (n) => n >= PASSES,
      { withinMs: 60_000, intervalMs: ALIGN_MS, message: () => `the step counter did not wrap ${PASSES} times (highest step ${highest})` },
    );
    await rt.ui.tap('STOP', { until: DRAINED });
    await rt.ui.tap('STOP', { until: DRAINED });

    expect(highest, 'the firmware wraps the track after its 12th step: the counter reaches step 11 and never 12').toBe(LENGTH - 1);
    await rt.session.expectNoFault('the service reads the live pattern');
  });
});
