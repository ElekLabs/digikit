import { servicePath } from '@digi/regression/runtime/service-files.ts';
import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import { kitMenu, kitSlotOne } from '@digi/regression/runtime/fx-track-ui.ts';
import { closeToMain, guestCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { ask, WITHIN } from './knob-user.ts';

// The number of replaced sounds of a track (finding 258): which operations of the firmware move it, and which do not. Only the firmware shows where it writes a sound.

/** The filter frequency of each device: the name of the knob (as device-knobs.device.test.ts) and its stock CC on channel 1. */
const CUTOFF = { dt2: { item: (7 << 8) | 36, cc: 74 }, dn2: { item: (5 << 8) | 67, cc: 16 }, st: { item: (47 << 8) | 28, cc: 74 } } as const;

cardRigs(
  'a sound that is replaced as a whole moves its number',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 4000 },
  (run: CardRig) => {
    const spec = () => {
      const modules = ['digikit/debug', 'test/knob-user'];
      return { modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: 300 };
    };

    test('a load, paste, clear, undo and kit load count; a turn, rename, save, machine, filter, reload and pattern change do not', async () => {
      const rt = await run.load('sound-replacements', spec());
      const s = steps(run, rt);
      // the Syntakt has no kit library, its sounds no filter type to choose, and its machines are on SYN
      const syntakt = run.device === 'st';
      const device = run.device as keyof typeof CUTOFF;
      const { item } = await ask(run, rt, 'l', 0, CUTOFF[device].item);
      const cutoff = async () => (await ask(run, rt, 'r', 0, item)).value;
      const turn = async (value: number) => {
        await sendCc(rt, 1, CUTOFF[device].cc, value);
        await pollUntil(rt.clock, cutoff, (v) => v === value << 8, { ...WITHIN, message: () => `the knob is ${value}` });
      };
      const mark = async () => (await ask(run, rt, 'm', 0)).value;
      const kit = async () => (await ask(run, rt, 'f', 0)).kit;
      let want = await s.counts();
      /** After `input`, which ends on these numbers, those of tracks 1 and 2 are the earlier ones plus `add`. */
      const counted = async (what: string, add: readonly [number, number], input: () => Input) => {
        want = [want[0] + add[0], want[1] + add[1]];
        await s.until(want, what, input());
      };
      /** An action that is done, which left the numbers as they were. */
      const unchanged = async (what: string) => expect(await s.counts(), what).toEqual(want);

      await turn(40);
      await s.saveSound();
      await turn(50);
      await unchanged('a turned knob and a saved sound');

      await counted('a sound loaded from the library', [1, 0], () => (end) => s.loadSound(end));

      await turn(60);
      const otherMark = async (tab: 'SRC' | 'SYN' | 'FLTR', what: string) => {
        const before = await mark();
        await s.otherChoice(tab, { state: mark, done: (m) => m !== before, what });
      };
      await otherMark(syntakt ? 'SYN' : 'SRC', 'another machine');
      if (!syntakt) await otherMark('FLTR', 'another filter type');
      await unchanged('a machine and a filter type chosen by hand');
      // the saved sound again: its filter has the knob that the rest of the test turns
      await counted('the sound loaded again', [1, 0], () => (end) => s.loadSound(end));

      await s.opens('RECORD', 'the sound of track 1 is copied', 'TRK');
      await s.selectTrack(2);
      await counted('a pasted sound', [0, 1], () => s.on('STOP', 'TRK'));
      await counted('the undo of the paste', [0, 1], () => s.on('STOP', 'TRK'));
      await counted('a cleared sound', [0, 1], () => s.on('PLAY', 'TRK'));
      await counted('the undo of the clear', [0, 1], () => s.on('PLAY', 'TRK'));
      await s.selectTrack(1);

      // TEMP SAVE, a turn and the reload of the pattern from it; then the reload of one track's sound
      await turn(40);
      await s.opens('YES', 'the temporary save', 'FUNC');
      // its popup takes a NO
      await closeToMain(rt);
      await turn(70);
      await rt.ui.tap('NO', { held: 'FUNC', until: { state: cutoff, done: (v) => v === 40 << 8, what: 'the temporary save is back' } });
      await unchanged('a reload of the pattern');
      await s.saveProject();
      await turn(70);
      await s.reloadTrack({ state: cutoff, done: (v) => v === 40 << 8, what: 'the saved sound of the track is back' });
      await unchanged('a reload of the sound of a track');

      if (!syntakt) {
        await s.saveKit();
        await unchanged('a saved kit');
        await counted('another kit loaded', [1, 1], () => (end) => s.loadKit(end));
      }

      const first = await kit();
      const other = { state: kit, done: (k: number) => k !== first, what: 'the kit of pattern 2' };
      const back = { state: kit, done: (k: number) => k === first, what: 'the kit of pattern 1' };
      await s.pattern(2, other);
      const second = await s.counts();
      await s.pattern(1, back);
      await unchanged('a change of pattern and back');

      // a copied pattern brings its kit to the other pattern, and the undo takes it back
      await s.opens('RECORD', 'the pattern is copied', 'FUNC');
      await s.pattern(2, other);
      await s.until([second[0] + 1, second[1] + 1], 'a pasted pattern', s.on('STOP', 'FUNC'));
      await s.until([second[0] + 2, second[1] + 2], 'the undo of the pasted pattern', s.on('STOP', 'FUNC'));
      await s.pattern(1, back);
      await unchanged('the numbers of pattern 1');

      // a cleared sequence and its undo write the same kit back
      await s.opens('PLAY', 'the sequence is cleared', 'FUNC');
      await s.opens('PLAY', 'the clear is undone', 'FUNC');
      await unchanged('a cleared sequence and its undo');

      // a new copy of the service has the numbers of the old one, and counts on
      expect(await run.usb(rt, (dk) => dk.reloadAndWait(servicePath('device-knobs')))).toEqual({ result: 0, unloaded: true });
      await unchanged('a reload of the service');
      await s.selectTrack(2);
      await counted('a cleared sound after the reload', [0, 1], () => s.on('PLAY', 'TRK'));
      await rt.session.expectNoFault('sound-replacements');
    });
  },
);

/** What an input ends on: a readback of the firmware. */
interface Until<T> {
  state: () => Promise<T>;
  done: (now: T) => boolean;
  what: string;
  withinMs?: number;
}
/** A panel input that ends on the numbers of tracks 1 and 2. */
type Input = (end: Until<number[]>) => Promise<void>;

/** The panel flows of the test and the numbers of tracks 1 and 2. */
function steps(run: CardRig, rt: TestRuntime) {
  const counts = async (): Promise<[number, number]> => [(await ask(run, rt, 'c', 0)).value, (await ask(run, rt, 'c', 1)).value];
  /** The panel input whose end is the two numbers. */
  const until = async (want: readonly number[], what: string, input: Input) => {
    await input({ state: counts, done: (now: number[]) => now[0] === want[0] && now[1] === want[1], what, withinMs: 20_000 });
  };
  /** The key `name` with `held` down. */
  const on =
    (name: string, held: string): Input =>
    (end) =>
      rt.ui.tap(name, { held, until: end });
  /** A key that moves a cursor or a selection: it ends when the screen shows another picture. */
  const press = async (name: string, held?: string) => {
    const before = await rt.session.frameHash();
    await rt.ui.tap(name, {
      until: { state: () => rt.session.frameHash(), done: (now: string) => now !== before, what: `${name} changes the screen` },
      ...(held ? { held } : {}),
    });
  };
  /** A key that opens or closes a view. */
  const opens = async (name: string, what: string, held?: string) => {
    const before = stackKey(await rt.ui.stack());
    await rt.ui.tap(name, { until: { stack: (now) => stackKey(now) !== before, what }, ...(held ? { held } : {}) });
  };
  /** The row of the menu of the sounds that the cursor is on: the menu keeps it between visits and it starts on the first row. */
  let menuRow = 0;
  /** Opens the menu of the sounds and moves the cursor to its row: PRESET has LOAD and SAVE, the Syntakt's SOUND menu has LOAD SOUND and SAVE SOUND as rows 3 and 4. */
  const soundMenu = async (row: 'load' | 'save') => {
    const syntakt = run.device === 'st';
    await opens(syntakt ? 'SOUND' : 'PRESET', 'the menu of the sounds', syntakt ? 'FUNC' : undefined);
    const want = (syntakt ? 3 : 0) + (row === 'save' ? 1 : 0);
    for (; menuRow < want; menuRow++) await press('DOWN');
    for (; menuRow > want; menuRow--) await press('UP');
  };
  return {
    counts,
    until,
    on,
    opens,
    selectTrack: (n: number) => press(`TRIG ${n}`, 'TRK'),
    /** Saves the sound of track 1 into the first slot of the library, with the name as offered: PRESET > SAVE, on the Syntakt FUNC + SOUND > SAVE SOUND. */
    async saveSound() {
      await soundMenu('save');
      await opens('YES', 'the list of slots');
      await opens('YES', 'the name');
      await opens('YES', 'the tags');
      await opens('YES', 'saved');
      await closeToMain(rt);
    },
    /** Loads the first sound of the library to track 1: PRESET > LOAD, on the Syntakt FUNC + SOUND > LOAD SOUND, which then asks for the track. */
    async loadSound(end: Until<number[]>) {
      await soundMenu('load');
      await opens('YES', 'the list of sounds');
      // the library is read from the card
      await rt.ui.wait({ state: () => guestCursor(rt).rows(), done: (rows: number) => rows > 0, what: 'the sounds are listed', withinMs: 20_000 });
      if (run.device === 'st') {
        await opens('YES', 'the question of the track');
        await rt.ui.tap('TRIG 1', { until: end });
      } else await rt.ui.tap('YES', { until: end });
      // the list may stay open after the load
      await closeToMain(rt);
    },
    /** FUNC + SRC opens the machine chooser, whose tabs are SRC and FLTR (RIGHT); the next row of the tab. */
    async otherChoice(tab: 'SRC' | 'SYN' | 'FLTR', end: Until<number>) {
      await opens(tab === 'SYN' ? 'SYN' : 'SRC', end.what, 'FUNC');
      if (tab === 'FLTR') await press('RIGHT');
      await press('DOWN');
      // YES chooses and the chooser stays: the mark of the sound shows the choice
      await rt.ui.tap('YES', { until: end });
      await closeToMain(rt);
    },
    /** SETTINGS > PROJECT > SAVE PROJECT: the reload of a sound reads the saved project. */
    async saveProject() {
      await savePanelProject(rt);
    },
    /** TRK + TRIG 1 + NO: the saved sound of track 1. */
    async reloadTrack(saved: Until<number>) {
      const button = rt.session.client;
      await button.inputButton(rt.session.key('TRK'), true);
      await button.inputButton(rt.session.key('TRIG 1'), true);
      await rt.ui.tap('NO', { until: saved });
      await button.inputButton(rt.session.key('TRIG 1'), false);
      await button.inputButton(rt.session.key('TRK'), false);
    },
    async saveKit() {
      await kitMenu(rt, 1);
      await opens('YES', 'the list of slots');
      await kitSlotOne(rt);
      await opens('YES', 'the name');
      await opens('YES', 'the tags');
      await opens('YES', 'saved');
      await closeToMain(rt);
    },
    async loadKit(end: Until<number[]>) {
      await kitMenu(rt, 0);
      await opens('YES', 'the list of kits');
      await kitSlotOne(rt);
      await rt.ui.tap('YES', { until: end });
    },
    /** PTN + TRIG n, stopped: its kit is the live one at once. */
    async pattern(n: number, end: Until<number>) {
      await opens('PTN', 'the pattern view');
      await rt.ui.tap(`TRIG ${n}`, { until: end });
      await closeToMain(rt);
    },
  };
}
