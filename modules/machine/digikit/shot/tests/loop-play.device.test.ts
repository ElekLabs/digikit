import fs from 'node:fs';
import path from 'node:path';
import { trackSetup } from '@digi/dk-session';
import { describeOn, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { machineHash } from '@digi/regression/runtime/machine-hash.ts';
import { knobIndex, soundObjectAddress } from '@digi/regression/runtime/machine-list.ts';
import { dynamicRange } from '@digi/regression/runtime/synth.ts';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { grid, placeOf } from '@digi/regression/runtime/glyph-screen.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { MS, repoRoot, resolveInputs, scheduledTurns, word } from '@digi/test-support';
import { afterAll, expect, test } from 'vitest';
import { storeSampleCard } from './store-sample-card.ts';
import { NOTE_SECONDS, tapMode, toneWav } from './wave-playhead.ts';

// An old loop of SHOT (PLAY 1 or 2) is a retired option of a list: the machines service, which turns the knobs, leaves it only when the user turns LOOP or XFD. Only the
// firmware shows the rest: that a project loads the old values as they are, that the first turn writes the successor and the defaults into the sound while a held trig
// locks the turned value alone, that the sound's PLAY decides it and not a lock of the held step, and that live recording keeps the turn.

const shot = 'digikit/shot';
const SHOT_TRACK = 2;
const STEP = 4;
const PAGE_KEY = 'SRC';
/** PLAY as it is stored: the loops of older sounds, and those that use LOOP and XFD. */
const [REV_OLD, FWD_OLD, FWD_ONLY, REV_NEW, FWD_NEW] = [1, 2, 3, 6, 7].map((mode) => mode << 8) as [number, number, number, number, number];
// The sound words of PLAY (knob 5), LOOP and XFD: the Digitakt II keeps LOOP and XFD on words 29 and 30, the Digitone II on its knobs A and D (finding 253).
const words = (device: 'dt2' | 'dn2') => ({
  play: knobIndex(device, 5),
  loop: device === 'dt2' ? 29 : knobIndex(device, 0),
  xfd: device === 'dt2' ? 30 : knobIndex(device, 3),
});

for (const device of ['dt2', 'dn2'] as const)
  describeOn(device, `SHOT loops of older sounds on the ${device}`, () => {
    let dir: string | undefined;
    afterAll(() => {
      if (dir) fs.rmSync(dir, { recursive: true, force: true });
      handle.runtime.session.keepDiagnostics();
    });
    const pack = (id: string) => ({ name: moduleStorePath(device, id), file: moduleArtifact(device, id) });
    const handle = runtimeRig(device, 'SHOT old loops', {
      lifecycle: 'fresh',
      image: { kind: 'daemon' },
      fresh: true,
      dsp: 'link',
      safety: { policy: 'off' },
      cards: {
        async cardImage() {
          const made = await storeSampleCard(device, {
            prefix: 'loop-play',
            name: 'loop-fixture',
            shotPack: pack(shot),
            debugPack: pack('digikit/debug'),
            wav: toneWav(NOTE_SECONDS),
            extra: [],
            syx: resolveInputs(device, FIRMWARE[device]).syx,
          });
          dir = made.dir;
          return made.card;
        },
      },
    }).fresh();

    test('a load keeps an old loop, and the first turn of LOOP or XFD leaves it, under a held trig and in live recording too', async () => {
      const rt = handle.runtime;
      await expectRuntimeBoot(rt);
      const events = await rt.listen({ fromBoot: true });
      const assigned = await events.until('MACHINE_TYPE_ASSIGNED', (e) => ((e.args[0]! >>> 0) & 0xffffff) === machineHash(shot, 'shot'), { withinMs: 1000 });
      const setup = trackSetup(rt.dk, events, { ready: { clock: rt.clock, withinMs: 30_000 }, runTime: { first: dynamicRange(device)[0], modules: () => rt.dk.modules() } });
      await setup.setMachine(SHOT_TRACK - 1, assigned.args[1]!);
      const { session, ui } = rt;
      const { client } = session;
      const at = words(device);
      const object = await soundObjectAddress(rt, device, SHOT_TRACK);
      // the halfword itself: the Digitone II's sound object lies on an odd address
      const halfwordAt = async (index: number) => {
        const address = object + 0x14 + 2 * index;
        const aligned = (address & ~3) >>> 0;
        const [high, low] = [await word(session, aligned), await word(session, aligned + 4)];
        return Number(((BigInt(high) << 32n) | BigInt(low)) >> BigInt(48 - 8 * (address - aligned))) & 0xffff;
      };
      const read = async () => [await halfwordAt(at.play), await halfwordAt(at.loop), await halfwordAt(at.xfd)];
      /** An older sound, as a project holds it: an old loop, and what another machine left where LOOP and XFD are now. It is written into the sound, saved and loaded. */
      const older = async (play: number) => {
        for (const [index, value] of [[at.play, play], [at.loop, 0x3000], [at.xfd, 0x2000]] as const)
          await client.call('mem.cf.write', { addr: object + 0x14 + 2 * index, hex: value.toString(16).padStart(4, '0') });
        await savePanelProject(rt);
        await loadPanelProject(rt);
        await pollEmulated(session, read, (w) => w.join() === [play, 0x3000, 0x2000].join(), { emulatedMs: 4000, message: () => `the load keeps the old values of PLAY ${play >> 8}` });
      };
      const turns = scheduledTurns(session, rt.clock);
      const shots = path.join(repoRoot(), 'out/shot-loop');
      const screen = async (name: string) => {
        fs.mkdirSync(shots, { recursive: true });
        fs.writeFileSync(path.join(shots, `screen-${device}-${name}.json`), JSON.stringify(await grid(session)));
      };

      /** Whether SHOT's first page is up: its slot glyph is on the screen. */
      const overlay = async () => placeOf(await grid(session), 'play/slot', true) !== undefined;
      /** Selects SHOT's track (TRK and its TRIG key), brings its first page up and runs `run` on it. */
      const onPage = async (run: () => Promise<void>) => {
        const held = [session.key('TRK'), session.key(`TRIG ${SHOT_TRACK}`)];
        for (const key of held) await client.inputButton(key, true);
        await client.runUntil({ elapsed: Number((await session.status()).elapsed) + 40 * MS });
        for (const key of held.toReversed()) await client.inputButton(key, false);
        // the page key walks the machine's two pages: press until the first one, with SHOT's controls, is the one on the screen
        for (let press = 0; press < 2 && !(await overlay()); press++) {
          const shown = JSON.stringify(await grid(session));
          await ui.tap(PAGE_KEY, { holdMs: 40, until: { state: () => grid(session), done: (s) => JSON.stringify(s) !== shown, what: `the ${PAGE_KEY} key changes the screen`, withinMs: 5000 } });
        }
        expect(await overlay(), "SHOT's controls are on the screen").toBe(true);
        await run();
      };
      await older(FWD_OLD);
      await onPage(async () => {
        // a held trig: the turn of PLAY locks the step, and the switch of the old loop goes into the sound
        const before = JSON.stringify(await grid(session));
        await tapMode(rt, 'RECORD');
        await ui.tap('TRIG 1', { holdMs: 40, until: { state: () => grid(session), done: (s) => JSON.stringify(s) !== before, what: 'the trig press changes the screen', withinMs: 5000 } });
        const step = session.key('TRIG 1');
        await client.inputButton(step, true);
        await turns.burst('ENC B', 8, STEP);
        expect(await read(), 'the switch is in the sound, the turned PLAY stays in the step').toEqual([FWD_NEW, 0, 0]);
        await client.inputButton(step, false);
        await tapMode(rt, 'RECORD');
      });

      // the step keeps its PLAY lock: the sound's old loop, not the lock, decides the turn of LOOP
      await older(FWD_OLD);
      await onPage(async () => {
        await tapMode(rt, 'RECORD');
        const step = session.key('TRIG 1');
        await client.inputButton(step, true);
        for (let i = 0; i < 4; i++) await turns.burst('ENC F', 1, STEP);
        await client.inputButton(step, false);
        await tapMode(rt, 'RECORD');
      });
      expect(await read(), 'the switch is in the sound: the successor and the defaults').toEqual([FWD_NEW, 0, 0]);

      await older(REV_OLD);
      await onPage(async () => {
        await turns.turnUntilMoved('ENC G', async () => (await read())[2]!, STEP);
        const [play, loop, xfd] = await read();
        expect([play, loop], 'PLAY takes its successor and LOOP its default').toEqual([REV_NEW, 0]);
        expect(xfd!, 'XFD turns on from its default').toBeLessThan(0x2000);
        // a further turn is the knob's own
        await turns.turnUntilMoved('ENC F', async () => (await read())[1]!, STEP);
        expect([(await read())[0], (await read())[2]], 'nothing else is written').toEqual([REV_NEW, xfd]);
        // PLAY offers each loop once: from REV.L one step up is FWD.L, the next FWD, and down again is FWD.L
        for (const [direction, mode] of [[1, FWD_NEW], [1, FWD_ONLY], [-1, FWD_NEW]] as const) {
          await turns.turnUntilMoved('ENC B', async () => (await read())[0]!, direction * STEP);
          expect((await read())[0], `PLAY steps ${direction > 0 ? 'up' : 'down'}`).toBe(mode);
        }
        await screen('controls');
      });

      await older(FWD_OLD);
      await onPage(async () => {
        // live recording: RECORD held, PLAY
        await client.inputButton(session.key('RECORD'), true);
        await tapMode(rt, 'PLAY');
        await client.inputButton(session.key('RECORD'), false);
        await turns.turnUntilMoved('ENC F', async () => (await read())[1]!, STEP);
        await client.inputTap(session.key('STOP'), 40 * MS);
      });
      const [play, loop] = await read();
      expect(play, 'live recording writes the switch into the sound').toBe(FWD_NEW);
      expect(loop!, 'LOOP turned on from its default').toBeLessThan(0x3000);
      // the other page, for the screen
      await onPage(async () => {
        const controls = JSON.stringify(await grid(session));
        await ui.tap(PAGE_KEY, { holdMs: 40, until: { state: () => grid(session), done: (s) => JSON.stringify(s) !== controls, what: 'the wave page is drawn', withinMs: 5000 } });
        await screen('wave');
      });
    });
  });
