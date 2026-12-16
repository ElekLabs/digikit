// SPIKE (throwaway): redraw cost of the wave page, profile of the MAIN core, and knob/key latency in emulated time.
import fs from 'node:fs';
import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { emulatorClock, waitClock } from '@digi/test-support';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { test } from 'vitest';
import { POSITION, SHOT_TRACK, WAVE_ENCODER, enc, secondPageRig, sourceView, tap } from './second-page-rig.ts';
import { encoder } from '@digi/test-support';

const OUT = process.env.SPIKE_OUT ?? '/tmp/spike-playhead';
const MS = 132_000;

describeOn('st', 'spike playhead A', () => {
  const { withShot } = secondPageRig('spike playhead');
  test('profile and latency on the wave page', async () => {
    fs.mkdirSync(OUT, { recursive: true });
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      const { session } = rt;
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await stableFrameHash(rt);
      const view = await sourceView(rt, base.object);
      await waitClock(emulatorClock(session), 1000);
      await rt.ui.tap('SYN', tap);
      await pollEmulated(session, () => view.page(), (p) => p === 1, { emulatedMs: 4000, message: 'page 2' });
      await stableFrameHash(rt);
      await waitClock(emulatorClock(session), 2000);
      const label = process.env.SPIKE_LABEL ?? 'run';
      // 1. profile of the main core over 5 emulated seconds on the wave page
      await rpc(session, 'cf.profile', { enable: true, core: 'main' });
      const s0: any = await session.status();
      await waitClock(emulatorClock(session), 5000);
      const s1: any = await session.status();
      const prof = await rpc<any>(session, 'cf.profile', { core: 'main' });
      fs.writeFileSync(`${OUT}/${label}.profile.json`, JSON.stringify({ s0, s1, prof }));
      await rpc(session, 'cf.profile', { enable: false, core: 'main' });
      // 2. latency of a knob turn and of a key press, paused, 0.25 ms steps
      await rpc(session, 'run.mode', { mode: 'paused' });
      const stepMs = 0.25;
      const lat = async (act: () => Promise<unknown>, read: () => Promise<number>, maxMs = 400) => {
        const before = await read();
        const e0 = Number(((await session.status()) as any).elapsed);
        await act();
        for (let k = 1; k <= maxMs / stepMs; k++) {
          await session.client.runUntil({ elapsed: e0 + Math.round(k * stepMs * MS) });
          if ((await read()) !== before) return k * stepMs;
        }
        return null;
      };
      const turns: (number | null)[] = [];
      for (let i = 0; i < 6; i++) {
        turns.push(await lat(() => session.client.inputTurn(encoder(enc(WAVE_ENCODER.start)), 1), () => word(SHOT_TRACK, POSITION.start)));
        await session.client.runUntil({ elapsed: Number(((await session.status()) as any).elapsed) + 150 * MS });
      }
      const keys: (number | null)[] = [];
      const synKey = session.key('SYN');
      for (let i = 0; i < 4; i++) {
        keys.push(await lat(() => session.client.inputButton(synKey, true), () => view.page()));
        await session.client.runUntil({ elapsed: Number(((await session.status()) as any).elapsed) + 60 * MS });
        await session.client.inputButton(synKey, false);
        await session.client.runUntil({ elapsed: Number(((await session.status()) as any).elapsed) + 1000 * MS });
      }
      fs.writeFileSync(`${OUT}/${label}.latency.json`, JSON.stringify({ turns, keys }));
      await rpc(session, 'run.mode', { mode: 'free' });
    });
  }, 600_000);
});
