// SPIKE (throwaway): redraw cost of the wave page (the machines service ticker invalidates it at 20 Hz in 8 s of every 16 s of the block clock),
// the MAIN profile per window, and knob/key latency in emulated time. Everything is recorded to JSON and read offline.
import fs from 'node:fs';
import { stableFrameHash } from '@digi/regression/runtime/panel-waits.ts';
import { describeOn } from '@digi/regression/runtime/devices.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { emulatorClock, encoder, waitClock } from '@digi/test-support';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { test } from 'vitest';
import { POSITION, SHOT_TRACK, WAVE_ENCODER, enc, secondPageRig, sourceView, tap } from './second-page-rig.ts';

const OUT = process.env.SPIKE_OUT ?? '/tmp/spike-playhead';
const MS = 132_000;

describeOn('st', 'spike playhead A', () => {
  const { withShot } = secondPageRig('spike playhead');
  test('profile and latency on the wave page', async () => {
    fs.mkdirSync(OUT, { recursive: true });
    await withShot([SHOT_TRACK], async ({ rt, base, word }) => {
      const { session } = rt;
      const clock = emulatorClock(session);
      await rt.ui.tap(`TRIG ${SHOT_TRACK}`, tap);
      await stableFrameHash(rt);
      const view = await sourceView(rt, base.object);
      await waitClock(clock, 1000);
      await rt.ui.tap('SYN', tap);
      await pollEmulated(session, () => view.page(), (p) => p === 1, { emulatedMs: 4000, message: 'page 2' });
      await stableFrameHash(rt);
      await waitClock(clock, 1500);
      const label = process.env.SPIKE_LABEL ?? 'st';
      const elapsed = async () => Number(((await session.status()) as any).elapsed);
      const rounds: any[] = [];
      const stepMs = 0.5;
      const latency = async (act: () => Promise<unknown>, read: () => Promise<number>, maxMs = 300) => {
        const before = await read();
        const e0 = await elapsed();
        await act();
        for (let k = 1; k <= maxMs / stepMs; k++) {
          await session.client.runUntil({ elapsed: e0 + Math.round(k * stepMs * MS) });
          if ((await read()) !== before) return k * stepMs;
        }
        return null;
      };
      const advance = async (ms: number) => void (await session.client.runUntil({ elapsed: (await elapsed()) + Math.round(ms * MS) }));
      const synKey = session.key('SYN');
      for (let r = 0; r < 14; r++) {
        const round: any = { r, t0_ms: (await elapsed()) / MS };
        await rpc(session, 'cf.profile', { enable: true, core: 'main' });
        const e0 = await elapsed();
        await waitClock(clock, 2000);
        const e1 = await elapsed();
        const prof = await rpc<any>(session, 'cf.profile', { core: 'main' });
        round.window_ms = (e1 - e0) / MS;
        if (r === 0) round.prof_full = prof;
        round.prof_keys = Object.keys(prof);
        round.paths = prof.paths;
      round.pcs = (prof.pc_samples ?? []).slice(0, 400);
        round.idle = { idle_pc: prof.idle_pc, host_ns: prof.host_ns, icount: prof.icount };
        round.prof = r === 0 ? undefined : { ...prof, pc_samples: undefined, raw: undefined };
        await rpc(session, 'cf.profile', { enable: false, core: 'main' });
        // latency trials, paused
        await rpc(session, 'run.mode', { mode: 'paused' });
        round.turn = await latency(() => session.client.inputTurn(encoder(enc(WAVE_ENCODER.start)), 1), () => word(SHOT_TRACK, POSITION.start));
        await advance(100);
        if (r % 3 === 1) {
          round.key = await latency(() => session.client.inputButton(synKey, true), () => view.page());
          await advance(80);
          await session.client.inputButton(synKey, false);
          await advance(1100);
          round.key_back = await latency(() => session.client.inputButton(synKey, true), () => view.page());
          await advance(80);
          await session.client.inputButton(synKey, false);
          await advance(300);
        }
        round.t1_ms = (await elapsed()) / MS;
        await rpc(session, 'run.mode', { mode: 'free' });
        rounds.push(round);
      }
      fs.writeFileSync(`${OUT}/${label}.rounds.json`, JSON.stringify(rounds));
    });
  }, 900_000);
});
