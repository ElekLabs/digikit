import { expect, test } from 'vitest';
import type { DkLogEvent } from '@digi/dk-session';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';
import { hasTrig, patternFlags, selectTrackFreeAt } from '@digi/regression/runtime/pattern-flags.ts';
import { ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { ask, type LearnState, learnState, live, WITHIN } from './midi-user.ts';

// The midi service over the firmware's note handlers: a note with a mapping runs an action of a module and does not reach them. test/midi-user makes the calls, and
// the action `hint` of test/shortcut-demo logs "on" and "off".

const WORD_ON = 0x6f6e0000; // "on\0\0": the first word of the MOD_LOG message
const WORD_OFF = 0x6f666600; // "off\0"
const isCall = (word: number) => (e: DkLogEvent) => (e.args[0]! | 0) === word;
/** `dk_midi_mapping::source` of a note and `::target` of an action, and the stages of LEARN. */
const SOURCE_NOTE = 3;
const TARGET_ACTION = 3;
const KNOB = 1;
const CONTROL = 2;
const ACTION = { module: nameHash('test/shortcut-demo'), item: nameHash('hint') };
const NOTE = { mapped: 60, learned: 62, plain: 64 } as const;

const param = () => {
  const out = Buffer.alloc(8);
  out.writeUInt32BE(ACTION.module, 0);
  out.writeUInt32BE(ACTION.item, 4);
  return out;
};

cardRigs(
  'a note runs an action',
  { devices: ['dt2', 'dn2', 'st'], dsp: 'link', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true, stallMs: 2000 },
  (run: CardRig) => {
    test('a note with a mapping runs the action and is not recorded, another note still is, and LEARN of an action takes a note', async () => {
      const modules = ['digikit/debug', 'test/midi-user', 'test/shortcut-demo'];
      const rt: TestRuntime = await run.load('midi-action', { modules, selection: modules.map((id) => run.mod(id).name), stableBlocks: 300 });
      const events = await ringWatch(rt, run.plan);
      const ran = async (what: string) => {
        await events.next('MOD_LOG', isCall(WORD_ON), 3000);
        await events.next('MOD_LOG', isCall(WORD_OFF), 3000);
        await expect(events.none('MOD_LOG', isCall(WORD_ON)), what).resolves.toBeUndefined();
      };

      // a sound track with no trig: the note of its channel is what live recording writes
      const track = await selectTrackFreeAt(rt, run.device, [...Array(16).keys()]);
      const channel = track + 1;
      const body = Buffer.alloc(17);
      body.write('s');
      body.writeUInt16BE(NOTE.mapped, 1);
      body.set([(SOURCE_NOTE << 4) | track, TARGET_ACTION << 5, 0, 0], 3);
      param().copy(body, 9);
      const saved = await ask(run, rt, body);
      expect(saved.result, 'the slot of the saved mapping').toBeGreaterThanOrEqual(0);
      await live(run, rt, saved.result);

      const trigs = async () => (await patternFlags(rt, run.device, track, undefined, 16)).filter(hasTrig).length;
      const rec = rt.session.key('RECORD');
      await rt.session.client.inputButton(rec, true);
      await panelKeys(rt).tap('PLAY');
      await rt.session.client.inputButton(rec, false);
      await sendNote(rt, channel, NOTE.mapped, 100);
      await sendNoteOff(rt, channel, NOTE.mapped);
      await ran('one run for one note');
      expect(await trigs(), 'the mapped note is not recorded').toBe(0);
      await sendNote(rt, channel, NOTE.plain, 100);
      await sendNoteOff(rt, channel, NOTE.plain);
      await pollUntil(rt.clock, trigs, (n) => n > 0, { ...WITHIN, message: () => 'a note without a mapping is recorded' });
      await panelKeys(rt).tap('STOP');

      const state = () => learnState(run, rt);
      const until = (done: (s: LearnState) => boolean, what: string) => pollUntil(rt.clock, state, done, { ...WITHIN, message: () => what });
      expect((await ask(run, rt, Buffer.concat([Buffer.from('n'), param()]))).result, 'LEARN starts for the action').toBe(0);
      await until((s) => s.stage === CONTROL, 'LEARN waits for a control');
      await sendNote(rt, channel, NOTE.learned, 100);
      await sendNoteOff(rt, channel, NOTE.learned);
      const learned = await until((s) => s.stage === KNOB, 'the mapping is saved');
      expect([learned.reason, learned.mapping.number, learned.mapping.source], 'the note that came').toEqual([0, NOTE.learned, (SOURCE_NOTE << 4) | track]);
      await live(run, rt, learned.slot);
      await sendNote(rt, channel, NOTE.learned, 100);
      await ran('the learned note runs the action');
      await rt.session.expectNoFault('note action');
    });
  },
);
