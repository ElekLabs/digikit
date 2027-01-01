import { servicePath } from '@digi/regression/runtime/service-files.ts';
import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { createProject, loadProject, savePanelProject, saveProjectAs } from '@digi/regression/runtime/project-menus.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import { kitMenu, kitSlotOne } from '@digi/regression/runtime/fx-track-ui.ts';
import { closeToMain } from '@digi/regression/runtime/menu-cursor.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { ask, WITHIN } from './knob-user.ts';

// The marks of replaced sounds (finding 258): which operations of the firmware mark a track, and which do not, and which project the marks belong to. Only the firmware
// shows where it writes a sound and when it gives the project another live stamp.

/** The marks: a bit for each track, bit 0 for track 1. */
const TRACK_1 = 1;
const TRACK_2 = 2;
const EVERY_TRACK = 0xffff;

/** The filter frequency of each device: the name of the knob (as device-knobs.device.test.ts) and its stock CC on channel 1. */
const CUTOFF = { dt2: { item: (7 << 8) | 36, cc: 74 }, dn2: { item: (5 << 8) | 67, cc: 16 }, st: { item: (47 << 8) | 28, cc: 74 } } as const;

cardRigs(
  'a sound that is replaced as a whole marks its track',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, savesLibrary: true, relaxFs: true, stallMs: 4000 },
  (run: CardRig) => {
    const spec = () => {
      const modules = ['digikit/debug', 'test/knob-user'];
      return { modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: 300 };
    };

    test('a load, paste, clear, undo and kit load mark; a turn, save, machine, filter, reload and pattern change do not, and another project has no mark', async () => {
      const rt = await run.load('sound-replacements', spec());
      const s = steps(run, rt);
      // the Syntakt has no kit library, its sounds no filter type to choose, and its machines are on SYN
      const syntakt = run.device === 'st';
      // an undo looks at the sounds of the sound tracks, which are eight on the Syntakt
      const UNDONE = syntakt ? 0xff : EVERY_TRACK;
      const { item } = await ask(run, rt, 'l', 0, CUTOFF[run.device].item);
      const cutoff = async () => (await ask(run, rt, 'r', 0, item)).value;
      const turn = async (value: number) => {
        await sendCc(rt, 1, CUTOFF[run.device].cc, value);
        await pollUntil(rt.clock, cutoff, (v) => v === value << 8, { ...WITHIN, message: () => `the knob is ${value}` });
      };
      const mark = async () => (await ask(run, rt, 'm', 0)).value;
      const kit = async () => (await ask(run, rt, 'f', 0)).kit;
      /** After `input`, which ends on these marks of the live kit, takes them: none is left. */
      const marks = async (what: string, want: number, input: () => Input) => {
        await s.until(want, what, input());
        await ask(run, rt, 't', 0, 0, want);
        expect(await s.marked(), `${what}: taken`).toBe(0);
      };
      /** An action that is done, which marked nothing. */
      const unmarked = async (what: string) => expect(await s.marked(), what).toBe(0);

      await unmarked('a fresh start');
      await turn(40);
      await s.saveSound();
      await turn(50);
      await unmarked('a turned knob and a saved sound');

      await marks('a sound loaded from the library', TRACK_1, () => (end) => s.loadSound(end));

      await turn(60);
      const otherMark = async (tab: 'SRC' | 'SYN' | 'FLTR', what: string) => {
        const before = await mark();
        await s.otherChoice(tab, { state: mark, done: (m) => m !== before, what });
      };
      await otherMark(syntakt ? 'SYN' : 'SRC', 'another machine');
      if (!syntakt) await otherMark('FLTR', 'another filter type');
      await unmarked('a machine and a filter type chosen by hand');
      // the saved sound again: its filter has the knob that the rest of the test turns
      await marks('the sound loaded again', TRACK_1, () => (end) => s.loadSound(end));

      await s.opens('RECORD', 'the sound of track 1 is copied', 'TRK');
      await s.selectTrack(2);
      await marks('a pasted sound', TRACK_2, () => s.on('STOP', 'TRK'));
      await marks('the undo of the paste', TRACK_2, () => s.on('STOP', 'TRK'));
      await marks('a cleared sound', TRACK_2, () => s.on('PLAY', 'TRK'));
      await marks('the undo of the clear', TRACK_2, () => s.on('PLAY', 'TRK'));
      await s.selectTrack(1);

      // TEMP SAVE, a turn and the reload of the pattern from it; then the reload of one track's sound
      await turn(40);
      await s.opens('YES', 'the temporary save', 'FUNC');
      // its popup takes a NO
      await closeToMain(rt);
      await turn(70);
      await rt.ui.tap('NO', { held: 'FUNC', until: { state: cutoff, done: (v) => v === 40 << 8, what: 'the temporary save is back' } });
      await unmarked('a reload of the pattern');
      await s.saveProject();
      await turn(70);
      await s.reloadTrack({ state: cutoff, done: (v) => v === 40 << 8, what: 'the saved sound of the track is back' });
      await unmarked('a reload of the sound of a track');

      if (!syntakt) {
        await s.saveKit();
        await unmarked('a saved kit');
        await marks('another kit loaded', EVERY_TRACK, () => (end) => s.loadKit(end));
      }

      const first = await kit();
      const other = { state: kit, done: (k: number) => k !== first, what: 'the kit of pattern 2' };
      const back = { state: kit, done: (k: number) => k === first, what: 'the kit of pattern 1' };
      await s.pattern(2, other);
      await unmarked('the kit of pattern 2');
      await s.pattern(1, back);
      await unmarked('a change of pattern and back');

      // a copied pattern brings its kit to the other pattern, and the undo takes it back
      await s.opens('RECORD', 'the pattern is copied', 'FUNC');
      await s.pattern(2, other);
      await marks('a pasted pattern', EVERY_TRACK, () => s.on('STOP', 'FUNC'));
      await marks('the undo of the pasted pattern', UNDONE, () => s.on('STOP', 'FUNC'));
      // an undo marks only the sounds that it changes: after a second paste the two kits are the same but for one turned knob of track 1
      await marks('the pattern pasted to stay', EVERY_TRACK, () => s.on('STOP', 'FUNC'));
      await turn(77);
      await marks('the pattern pasted over the turned knob', EVERY_TRACK, () => s.on('STOP', 'FUNC'));
      await marks('the undo, which brings the turned knob back', TRACK_1, () => s.on('STOP', 'FUNC'));
      await s.pattern(1, back);
      await unmarked('the marks of pattern 1');

      // a cleared sequence and its undo write the same kit back
      await s.opens('PLAY', 'the sequence is cleared', 'FUNC');
      await s.opens('PLAY', 'the clear is undone', 'FUNC');
      await unmarked('a cleared sequence and its undo');

      // a mark that was not taken, for a new copy of the service and for the saves
      await s.selectTrack(2);
      await s.until(TRACK_2, 'a cleared sound before the reload', s.on('PLAY', 'TRK'));
      expect(await run.usb(rt, (dk) => dk.reloadAndWait(servicePath('device-knobs')))).toEqual({ result: 0, unloaded: true });
      expect(await s.marked(), 'the new copy of the service has the mark').toBe(TRACK_2);
      await s.saveProject();
      expect(await s.marked(), 'a saved project').toBe(TRACK_2);
      await saveProjectAs(rt, 1);
      expect(await s.marked(), 'a project saved as another one').toBe(TRACK_2);

      // another project: none of the marks, and its own from then on
      await loadProject(rt, 0, { from: 1, saved: [0, 1], dirty: 'discard' });
      await unmarked('a loaded project, which the load itself does not mark');
      await s.selectTrack(2);
      await s.until(TRACK_2, 'a cleared sound of the loaded project', s.on('PLAY', 'TRK'));
      await createProject(rt, [0, 1]);
      await unmarked('a new project');
      await s.selectTrack(2);
      await marks('a cleared sound of the new project', TRACK_2, () => s.on('PLAY', 'TRK'));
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
/** A panel input that ends on the marks of the live kit. */
type Input = (end: Until<number>) => Promise<void>;

/** The panel flows of the test and the marks of the live kit. */
function steps(run: CardRig, rt: TestRuntime) {
  const marked = async () => (await ask(run, rt, 'c', 0)).value;
  /** The panel input whose end is these marks. */
  const until = async (want: number, what: string, input: Input) => {
    await input({ state: marked, done: (now: number) => now === want, what, withinMs: 20_000 });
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
    marked,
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
    async loadSound(end: Until<number>) {
      await soundMenu('load');
      await opens('YES', 'the list of sounds');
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
    async loadKit(end: Until<number>) {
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
