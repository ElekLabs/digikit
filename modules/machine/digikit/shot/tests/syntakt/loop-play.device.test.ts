import { describeOn } from '@digi/regression/runtime/devices.ts';
import { knobIndex, soundObjectAddress } from '@digi/regression/runtime/machine-list.ts';
import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { repoRoot, scheduledTurns } from '@digi/test-support';
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from 'vitest';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { SHOT_TRACK, onScreen, overlay, secondPageRig } from './second-page-rig.ts';

// An old loop of SHOT on the Syntakt: LOOP and XFD are knobs 6 and 7 of the sound, where another machine may have left values. A project load keeps them and the old PLAY; the
// first turn of LOOP or XFD gives PLAY its successor and both knobs their defaults, then turns (the machines service; docs/design/shot-loop-start-crossfade.md).

const slots = deviceProfile('st').modules!.knobs!.param_slots!;
const at = { play: knobIndex('st', slots[3]!), loop: knobIndex('st', slots[5]!), xfd: knobIndex('st', slots[6]!) };
const FWD_OLD = 2 << 8;
const FWD_ONLY = 3 << 8;
const FWD_NEW = 7 << 8;

describeOn('st', 'SHOT loops of older sounds on the Syntakt', () => {
  const { withShot } = secondPageRig('SHOT old loops');
  test('a load keeps an old loop, a turn of LOOP or XFD leaves it, and PLAY offers each loop once', async () => {
    await withShot([SHOT_TRACK], async ({ rt, word }) => {
      const { session } = rt;
      const read = async () => Promise.all([slots[3]!, slots[5]!, slots[6]!].map((position) => word(SHOT_TRACK, position)));
      const units = (raw: number) => raw >> 8;
      const object = await soundObjectAddress(rt, 'st', SHOT_TRACK);
      for (const [index, value] of [[at.play, FWD_OLD], [at.loop, 0x3000], [at.xfd, 0x2000]] as const)
        await session.client.call('mem.cf.write', { addr: object + 0x14 + 2 * index, hex: value.toString(16).padStart(4, '0') });
      await savePanelProject(rt);
      await loadPanelProject(rt);
      await pollEmulated(session, read, (w) => w.join() === [units(FWD_OLD), 0x30, 0x20].join(), { emulatedMs: 4000, message: () => 'the load keeps the old values' });

      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, onScreen(rt, overlay, 'TRIG shows the SRC page of SHOT'));
      const turns = scheduledTurns(session, rt.clock);
      await turns.turnUntilMoved('ENC G', () => word(SHOT_TRACK, slots[6]!), 4);
      const [play, loop, xfd] = await read();
      expect([play, loop], 'PLAY takes its successor and LOOP its default').toEqual([units(FWD_NEW), 0]);
      expect(xfd!, 'XFD turns on from its default').toBeLessThan(0x20);
      await turns.turnUntilMoved('ENC F', () => word(SHOT_TRACK, slots[5]!), 4);
      expect([(await read())[0], (await read())[2]], 'nothing else is written').toEqual([units(FWD_NEW), xfd]);
      for (const [direction, mode] of [[1, FWD_ONLY], [-1, FWD_NEW]] as const) {
        await turns.turnUntilMoved('ENC B', () => word(SHOT_TRACK, slots[3]!), direction * 4);
        expect(await word(SHOT_TRACK, slots[3]!), `PLAY steps ${direction > 0 ? 'up' : 'down'}`).toBe(units(mode));
      }
      const shots = path.join(repoRoot(), 'out/shot-loop');
      fs.mkdirSync(shots, { recursive: true });
      fs.writeFileSync(path.join(shots, 'screen-st-controls.json'), JSON.stringify(await grid(session)));
      await rt.ui.tap('SYN', onScreen(rt, (screen) => !overlay(screen), 'SYN pages to the wave page'));
      fs.writeFileSync(path.join(shots, 'screen-st-wave.json'), JSON.stringify(await grid(session)));
    });
  });
});
