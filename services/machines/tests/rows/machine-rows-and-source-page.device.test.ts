import { expectNoRefusedCalls } from '@digi/regression/runtime/service-symbols.ts';
import { frameRows, litPixels, pollUntil, readViewStack, readWord, viewStackFacts } from '@digi/test-support';
import { emulatorRead, type Session } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import { captureRemoteOled } from '@digi/regression/runtime/remote.ts';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { FIRMWARE, describeOn } from '@digi/regression/runtime/devices.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { dspBytes } from '@digi/regression/runtime/dsp-state.ts';
import { pickSine, stableFrameHash, waitPagePopupClosed, type Rt } from '@digi/regression/runtime/panel-waits.ts';
import { dynType } from '@digi/regression/runtime/machine-type.ts';
import { decodeTables, selectDt2, trackType } from '@digi/regression/runtime/project-kit.ts';
import { ENCODERS, expectLoaded, namedKnobs, tableSymbols, turnChangesOneWord } from './machines-kit.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the firmware's tables, list, commit and SRC knob for a run-time machine, and the SourcePageView page vector, page index and page keys for an added type against the stock sample machines",
  devices: ['dt2'],
  dsp: 'sharc',
  modules: ['test/sine', 'core/services/machines'],
  plusdrive: true,
});

/**
 * What `machines.dks` does for a run-time machine on the Digitakt II (`test/sine`: machine Sine, one parameter Level). The row is in the tables, the machine is in the
 * list, YES commits its type on the track, and the SRC page edits the Sound word of its parameter (exactly the mirror index of the Level row). The stock SRC, FLTR and AMP
 * frames of a track are the same with and without the module on the card. Replaces the patch-time smoke cell of `test/machine-clone`, see
 * docs/plans/ledgers/smoke-machines-cells.md. One emulator start, two boots of it (the plain runtime, then the card with the module), SHARC for the module's DSP part.
 */
const ID = 'test/sine';
/** The DSP's copy of the TX type word of track 1 (one short per track, `0x255970 + 2t`), set by the first frame after a trig (finding 02 "DM 0x255970"; finding 49). Resolved from the port anchor of DT2 1.17. */
const DSP_TYPE_CACHE = portAnchorAddress('dt2', FIRMWARE.dt2, 'dsp.voice.value.type_cache');

/** The frames of the stock SRC pages (two presses: the second page), FLTR and AMP of track 1 (the menu frames of the old cell are not compared). */
async function stockFrames(rt: Rt, expected?: string[]): Promise<string[]> {
  const frames: string[] = [];
  for (const key of ['SRC', 'SRC', 'FLTR', 'AMP']) {
    const keyAt = await rt.clock.now();
    await rt.ui.tap(key, { until: { drained: true } });
    // the title bar shows the page's popup for a fixed emulated time after the key; the whole frame, header included, is compared once it is closed
    await waitPagePopupClosed(rt, keyAt);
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
  const run = cardRig('dt2', 'machine-rows-and-source-page', {
    dsp: 'sharc',
    roots: RT,
    symbols: tableSymbols('dt2'),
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
    await rt.ui.tap('SRC', { until: { drained: true } });
    const edit = await turnChangesOneWord(rt, ENCODERS[knobs[0]!.knob]!, -12);
    expect(edit.index, 'Level edits the Sound word of its mirror index').toBe((tables.params['Level'] as { mirror: number }).mirror);
    expect(edit.after, 'Level moved down').toBeLessThan(edit.before);
    await session.expectNoFault('Sine selected, SRC knob turned');
    await expectNoRefusedCalls(rt, run.plan, 'machines');
  }, 900_000);
});

// ---- The SRC page of an added machine (was src-page-dt2.device.test.ts) ----

/**
 * The SRC page of a run-time machine on the Digitakt II has ONE page (finding 50, "One SRC page for an added machine"): `core/rows` hooks `SourcePageView::vfunc_4` and cuts the
 * view's page vector to one entry for a type from `machines.first` up, so the page dots are not drawn, SRC again, UP and DOWN do not flip, and the page index stays 0. The stock sample
 * machines (SAMPLE, WERP, REPITCH: types 0, 1, 3) keep their two pages, also on the track that held a run-time machine before. Port of the Python scenario `pages-dyn-pluck`
 * (docs/plans/ledgers/pages-dyn-pluck.md). The state is read from the view object (page vector and index of the SourcePageView), which is what the dots, the page keys and the sample view
 * follow; a device test because only the firmware's view code shows it. The encoders of the page are covered by the rows test above.
 */
/** `ParameterPageView` fields (finding 50, "The page list is a vector per view"): the page vector's begin and end pointers (4-byte entries) and the current page index. */
const PAGES_BEGIN = 0x7c;
const PAGES_END = 0x80;
const PAGE_INDEX = 0x90;
/** `SourcePageView`'s vptr on DT2 1.17 (its vtable `0x401edc90` + 8): the SRC page is not the top view while a help bubble or popup stands above it, so the view is found in the stack by class. */
const SOURCE_PAGE_VPTR = 0x401edc98;
/** The stock machines that have a sample view on a second page, and the list positions (from the top of the SRC list) that reach them. */
const STOCK_SAMPLE_TYPES = [0, 1, 3];
const STOCK_POSITIONS = [0, 1, 2, 3, 4, 5, 6];

/** The page dots of the SRC page: the right edge, pixel rows 30 to 43 (the old scenario's 4x region 496..512 by 120..172). */
const hasDots = (frame: Uint8Array): boolean => litPixels(frame, 124, 128, 30, 43) > 0;
/** The sample view: a line across the waveform area, pixel row 39 more than 75 of 128 columns lit (the knob page has no long line there). */
const hasSampleView = (frame: Uint8Array): boolean => litPixels(frame, 0, 128, 39, 40) > 75;
/** The frame body starts below the header (pixel row 11): the header shows the project name, a popup or the machine name by timing. */
const BODY_ROW = 11;

/** The frame once the screen holds still: two reads 100 ms of emulated time apart are equal. */
async function stableFrame(rt: Rt): Promise<Uint8Array> {
  let last: string | undefined;
  const { frame } = await pollUntil(
    rt.clock,
    async () => {
      const frame = await rt.session.frameBytes();
      const key = Buffer.from(frame).toString('hex');
      const stable = key === last;
      last = key;
      return { frame, stable };
    },
    (r) => r.stable,
    { withinMs: 5000, intervalMs: 100, message: 'the SRC frame holds still for 100 ms of emulated time' },
  );
  return frame;
}

async function pageState(session: Session): Promise<{ pages: number; index: number }> {
  const read = emulatorRead(session);
  const facts = viewStackFacts(session.options.device);
  if (!facts) throw new Error('no [ui] facts');
  const top = (await readViewStack(read, facts)).find((v) => v.vptr === SOURCE_PAGE_VPTR);
  if (!top) throw new Error('no SourcePageView on the view stack');
  const word = readWord(read);
  return { pages: ((await word(top.view + PAGES_END)) - (await word(top.view + PAGES_BEGIN))) / 4, index: await word(top.view + PAGE_INDEX) };
}

/** The page state once the SRC page has drawn and the hook has acted (the vector holds its final length for the track's type). */
async function settledPages(rt: Rt, pages: number): Promise<{ pages: number; index: number }> {
  return pollUntil(rt.clock, () => pageState(rt.session), (s) => s.pages === pages, {
    withinMs: 3000,
    intervalMs: 50,
    message: `the SRC page view holds ${pages} page(s)`,
  });
}

describeOn('dt2', `DT2 ${FIRMWARE.dt2} the SRC page of a run-time machine has one page`, () => {
  const run = cardRig('dt2', 'source-page', {
    dsp: 'link',
    roots: RT,
    symbols: tableSymbols('dt2'),
    initial: (rig) => ({ modules: [ID], selection: [rig.mod(ID).name] }),
  });

  /** Choose each stock list position and check the two pages of the sample machines: the page key flips the page. */
  async function expectStockTwoPages(rt: Rt, when: string): Promise<void> {
    const seen: number[] = [];
    for (const position of STOCK_POSITIONS) {
      await pickSine(rt, position, 14);
      const type = await trackType(rt.session, 1);
      if (!STOCK_SAMPLE_TYPES.includes(type)) continue;
      seen.push(type);
      await rt.ui.tap('SRC', { until: { drained: true } });
      // The SRC page is already open when the machine is chosen from its list, so this tap flips the page: the start page is whichever one the tap landed on.
      const start = (await settledPages(rt, 2)).index;
      expect([0, 1], `${when}: stock type ${type} has two pages`).toContain(start);
      const first = await stableFrame(rt);
      await rt.ui.tap('SRC', { until: { drained: true } });
      expect((await pageState(rt.session)).index, `${when}: stock type ${type}: SRC again flips to the other page`).toBe(1 - start);
      const second = await stableFrame(rt);
      expect([hasDots(first), hasDots(second)], `${when}: stock type ${type} draws the page dots on both pages`).toEqual([true, true]);
      expect(hasSampleView(first) || hasSampleView(second), `${when}: stock type ${type} draws the sample view on one page`).toBe(true);
    }
    expect(seen.toSorted(), `${when}: the sample machines were reached`).toEqual(STOCK_SAMPLE_TYPES);
  }

  test('an added machine has one SRC page, the stock sample machines keep two', async () => {
    const rt = await run.first();
    await expectStockTwoPages(rt, 'before');

    const type = await dynType(rt.session, run.plan, ID, 'sine');
    await pickSine(rt, 7, 14);
    expect(await trackType(rt.session, 1), 'track 1 holds the run-time machine').toBe(type);
    await rt.ui.tap('SRC', { until: { drained: true } });
    expect(await settledPages(rt, 1), 'one page, on page 0').toMatchObject({ index: 0 });
    const idle = await stableFrame(rt);
    expect(hasDots(idle), 'the added machine draws no page dots').toBe(false);
    expect(hasSampleView(idle), 'the added machine draws no sample view').toBe(false);
    for (const key of ['SRC', 'DOWN', 'UP']) {
      await rt.ui.tap(key, { until: { drained: true } });
      expect(await pageState(rt.session), `${key} does not flip the page of an added machine`).toEqual({ pages: 1, index: 0 });
      const frame = await stableFrame(rt);
      expect(frameRows(frame, BODY_ROW) === frameRows(idle, BODY_ROW), `${key} leaves the frame body unchanged`).toBe(true);
      expect([hasDots(frame), hasSampleView(frame)], `${key}: still no dots and no sample view`).toEqual([false, false]);
    }

    await expectStockTwoPages(rt, 'after the added machine was on the track');
    await rt.session.expectNoFault('SRC pages');
  }, 900_000);
});
