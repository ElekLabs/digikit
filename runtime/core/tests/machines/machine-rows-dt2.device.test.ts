import { expectNoRefusedCalls } from '@digi/regression/runtime/service-symbols.ts';
import { pollUntil } from '@digi/test-support';
import { expect, test } from 'vitest';
import { captureRemoteOled } from '@digi/regression/runtime/remote.ts';
import { cardRig, RT } from '@digi/regression/runtime/card-rig.ts';
import { FIRMWARE, describeOn } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { dspBytes, dspWords } from '@digi/regression/runtime/dsp-state.ts';
import { selectTrack } from '@digi/regression/runtime/fx-track-ui.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { REDRAW, stableFrameHash, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import { decodeTables, dynType, selectDt2, trackType } from '@digi/regression/runtime/project-kit.ts';
import { planSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { ENCODERS, expectLoaded, holdTrig, namedKnobs, soundWord, tableSymbols, turnChangesOneWord } from './machines-kit.ts';

/**
 * What `machines.dks` does for a run-time machine on the Digitakt II (`test/sine`: machine Sine, one parameter Level). The row is in the tables, the machine is in the
 * list, YES commits its type on the track, and the SRC page edits the Sound word of its parameter (exactly the mirror index of the Level row). The stock SRC, FLTR and AMP
 * frames of a track are the same with and without the module on the card. The parameter is an LFO destination: its row has the mask 0x1e00, the DEST list of LFO 1 on the
 * MOD page holds it, and an LFO on it moves the word the machine's DSP code gets (docs/findings/162-lfo-destination-mask.md). On track 16 the DSP's parameter word of Level
 * is the track's own Sound word (the frame's knob halfwords of tracks 10 to 16 lie above halfword 511). Replaces the patch-time smoke cell of `test/machine-clone`, see
 * docs/plans/ledgers/smoke-machines-cells.md. One emulator start, two boots of it (the plain runtime, then the card with the module), SHARC for the module's DSP part.
 */
const ID = 'test/sine';
/** The DSP's copy of the TX type word of track 1 (one short per track, `0x255970 + 2t`), set by the first frame after a trig (finding 02 "DM 0x255970"; finding 49). Resolved from the port anchor of DT2 1.17. */
const DSP_TYPE_CACHE = portAnchorAddress('dt2', FIRMWARE.dt2, 'dsp.voice.value.type_cache');
/** LFO 1 of a track: the MIDI CCs of SPD, DEST and DEPTH, and the Sound word of DEST (the mirror index of the row `0x4e`; the value is the destination's mirror index << 8). */
const LFO1 = { spd: 102, dest: 105, depth: 109, destWord: 4 } as const;
/** Word 9 of a parameter row (+0x24): the LFO destination mask; 0x1e00 lets every LFO name the row (finding 162). `decodeTables` gives it as `template_words[5]`. */
const LFO_DEST_ALL = 0x1e00;

/** The frames of the stock SRC pages (two presses: the second page), FLTR and AMP of track 1 (the menu frames of the old cell are not compared). */
async function stockFrames(rt: Rt, expected?: string[]): Promise<string[]> {
  const frames: string[] = [];
  for (const key of ['SRC', 'SRC', 'FLTR', 'AMP']) {
    await rt.ui.tap(key, { until: { ms: 300, why: REDRAW } });
    // stableFrameHash already polls on state (equal frame over two reads) and its result is the compared value, so it stays
    frames.push(await stableFrameHash(rt));
    // with `expected` (the loaded boot): keep the screen of each page that differs from the stock one
    if (expected && frames.at(-1) !== expected[frames.length - 1]) {
      const name = `stock-frame-${frames.length}-${key}`;
      console.info(`${name} screen: ${await captureRemoteOled(rt.session, name)}`);
    }
  }
  return frames;
}

describeOn('dt2', `DT2 ${FIRMWARE.dt2} machines.dks: the SRC page of a run-time machine`, () => {
  const run = cardRig('dt2', 'machine-rows-dt2', {
    dsp: 'sharc',
    roots: RT,
    symbols: [...tableSymbols('dt2'), '_dv_params'],
    initial: () => ({}),
  });

  test('rows, list entry, committed type and the SRC knob of Sine', async () => {
    const plain = await run.first();
    const stock = await stockFrames(plain);
    if (new Set(stock).size === 1) {
      // the keys changed nothing on the plain boot: keep the screen and the status for the diagnosis
      const status = await plain.session.status();
      console.info(`plain boot ignored the page keys: mode ${status.mode}, cf ${JSON.stringify(status.cf)}`);
      console.info(`plain-stock screen: ${await captureRemoteOled(plain.session, 'plain-stock')}`);
    }
    expect(new Set(stock).size, 'the stock pages show different frames').toBeGreaterThan(1);

    const rt = await run.load('with-machines', { modules: [ID], selection: [run.mod(ID).name] });
    const { session } = rt;
    await expectLoaded(rt, run);
    await session.expectNoFault('machines.dks loaded');
    expect(await stockFrames(rt, stock), 'the stock SRC, FLTR and AMP pages show the same frames with machines.dks loaded').toEqual(stock);

    const tables = await decodeTables(session, run.plan);
    const row = tables.machines['Sine'] as { short: string; clone_of: number; knobs: (string | number)[] };
    expect(row, 'the machine row').toMatchObject({ short: 'SIN', clone_of: 0 });
    const knobs = namedKnobs(row.knobs);
    expect(knobs.map((k) => k.name)).toEqual(['Level']);

    // the list has the entry (the hint is its place with the stock machines) and the choice reaches the track
    const type = await dynType(session, run.plan, ID, 'sine');
    expect(type, 'a run-time type (the range of core/rows)').toBeGreaterThanOrEqual(16);
    await selectDt2(rt, 1, type, 7);
    expect(await trackType(session, 1), 'track 1 holds the type of Sine').toBe(type);

    // a trig: the DSP's type cache of track 1 holds the type (the removed clone cell read the selector 8 of its clone there; `equiv-dt2-sine` pins the audio, pending approval)
    await rt.ui.tap('TRIG 1', { until: { drained: true } });
    // the first byte of the short is the type (a type is below 256), as the removed cell read the selector there
    await pollUntil(rt.clock, async () => (await dspBytes(session, DSP_TYPE_CACHE, 1))[0]!, (b) => b === type, {
      withinMs: 3000,
      message: 'the DSP type cache of track 1 holds the machine type',
      intervalMs: 50,
    });

    // the SRC page: the Level knob edits one Sound word (Level starts at its maximum, so it is turned down)
    await rt.ui.tap('SRC', { until: { ms: 300, why: REDRAW } });
    const edit = await turnChangesOneWord(rt, ENCODERS[knobs[0]!.knob]!, -12);
    expect(edit.index, 'Level edits the Sound word of its mirror index').toBe((tables.params['Level'] as { mirror: number }).mirror);
    expect(edit.after, 'Level moved down').toBeLessThan(edit.before);

    // The parameter is an LFO destination. Level has the default glyph, whose template row (the dormant Crossfade row) has no destination mask.
    const level = tables.params['Level'] as { mirror: number; template_words: number[] };
    expect(level.template_words[5], 'the row of Level has the LFO destination mask').toBe(LFO_DEST_ALL);
    // The DEST list of LFO 1 (ModDestListView keeps the rows whose mask allows the LFO): a turn of D on the MOD page opens it, UP goes to its top, row i and
    // YES store that row's mirror index in the DEST word. A CC would be no proof: the MIDI path stores any index. DEST starts on TUNE, a row of the list.
    const destNow = async () => (await soundWord(session, LFO1.destWord)) >> 8;
    await sendCc(rt, 1, LFO1.dest, 25);
    await rt.ui.wait({ state: destNow, done: (d: number) => d === 25, withinMs: 2000, what: 'the CC set DEST of LFO 1 to TUNE' });
    await rt.ui.tap('MOD', { until: { ms: 600, why: REDRAW } });
    const listed: number[] = [];
    for (let i = 0; i < 8 && !listed.includes(level.mirror); i++) {
      await rt.ui.turn('ENC D', 4, { until: { ms: 400, why: 'the DEST list opens (a view with no state a test reads)' } });
      for (let up = 0; up < 24; up++) await rt.ui.tap('UP', { until: { ms: 40, why: REDRAW } });
      for (let down = 0; down < i; down++) await rt.ui.tap('DOWN', { until: { ms: 40, why: REDRAW } });
      await rt.ui.tap('YES', { until: { ms: 400, why: 'the list closes and stores the row (the DEST word may keep its value)' } });
      listed.push(await destNow());
    }
    console.info(`the first rows of the DEST list of LFO 1 (mirror indices): ${JSON.stringify(listed)}`);
    expect(listed, 'the DEST list of LFO 1 holds Level').toContain(level.mirror);

    // LFO 1 on Level at full depth: the word the machine's render gets (`_dv_params` word 0, written while a voice renders) swings
    await sendCc(rt, 1, LFO1.spd, 100);
    await sendCc(rt, 1, LFO1.depth, 127);
    await rt.ui.tap('SRC', { until: { ms: 300, why: REDRAW } });
    const seen: number[] = [];
    await holdTrig(rt, true);
    try {
      for (let i = 0; i < 60; i++) {
        seen.push((await dspBytes(session, planSymbol(run.plan, '_dv_params'), 4)).readUInt32LE(0));
        await rt.ui.wait({ ms: 15, why: 'the LFO moves between two reads' });
      }
    } finally {
      await holdTrig(rt, false);
    }
    expect(Math.max(...seen) - Math.min(...seen), `the LFO swings Level at the DSP (${Math.min(...seen)} to ${Math.max(...seen)})`).toBeGreaterThan(0x1000);
    // Track 16: the DSP gets the parameter word of the track's own knob. The knob halfwords of track t start at 0x6d + 48 t of the frame, so those
    // of tracks 10 to 16 lie above halfword 511; `_dv_params` holds the words the adapter read for the voice that renders (word 0: Level).
    await selectTrack(rt, 16);
    await selectDt2(rt, 16, type, 7);
    await rt.ui.tap('SRC', { until: { ms: 300, why: REDRAW } });
    const encoder = ENCODERS[knobs[0]!.knob]!;
    // turned below the Level of track 1, so the word cannot be a leftover of the note of track 1
    let level16 = await soundWord(session, edit.index, 16);
    for (let n = 0; n < 4 && level16 >= edit.after; n++) level16 = (await turnChangesOneWord(rt, encoder, -12, 16)).after;
    expect(level16, 'Level of track 16 is below Level of track 1').toBeLessThan(edit.after);
    await holdTrig(rt, true, 'TRIG 16');
    try {
      await pollUntil(rt.clock, async () => (await dspWords(session, planSymbol(run.plan, '_dv_params'), 1))[0]!, (w) => w === level16, {
        withinMs: 3000,
        message: `the DSP's Level word of the voice of track 16 is the track's Sound word (${level16})`,
        intervalMs: 50,
      });
    } finally {
      await holdTrig(rt, false, 'TRIG 16');
    }
    await session.expectNoFault('Sine selected on tracks 1 and 16, SRC knob turned');
    await expectNoRefusedCalls(rt, run.plan, 'machines');
  }, 900_000);
});
