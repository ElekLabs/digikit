import fs from 'node:fs';
import path from 'node:path';
import { encoder } from '@digi/test-support';
import { expect } from 'vitest';
import { hold, tap, wait } from '@digi/regression/runtime/stepped-panel.ts';
import { dn2Tests, type Dn2 } from './shot-dn2-support.ts';

/**
 * Does a sample load move a stock note or a sample of the stock sound? A measurement, run by hand twice from the same boot script, once with no load and once with loads
 * while the pattern plays, and compared (docs/design/dn2-sample-pool.md section 9). It is no gate test (`.manual.`).
 *
 *     for L in 0 1; do SHOT_TIMING_LOADS=$L SHOT_TIMING_OUT=$PWD/out/shot-timing/$L DIGI_DSPI_LOG=$PWD/out/shot-timing/$L/dspi.bin \
 *       DIGI_EMU_DSP=sharc DIGI_PATCHKIT_LIVE=1 node tools/devtools/emu-slot.mjs -- pnpm --filter @digi/regression test:runtime \
 *       ../../modules/machine/digikit/shot/tests/shot-load-timing.manual.device.test.ts; done
 *     uv run python -m tools.emulator.dspi_log compare out/shot-timing/{0,1}/run.json    # frames, note starts, stock block times
 *     cmp out/shot-timing/{0,1}/play.wav                                                  # no output: every sample is the same
 *
 * The default split (0xa80) and mask bytes are those of the DN2 1.12 frame: before 0xa80 lies the stock firmware's part, from it the
 * tail of core/dsp-link (docs/findings/31).
 *
 * The pattern: tracks 2 to 16, stock machines with a trig on all 16 steps and their effect sends and effect settings turned up. Track 1 holds SHOT and has no trig, so
 * the samples that load are not played: every sample of the output is stock sound. The run with no load sends as many requests, so both see the same SysEx traffic.
 */
const LOADS = process.env.SHOT_TIMING_LOADS === '1';
const OUT = path.resolve(process.env.SHOT_TIMING_OUT ?? 'out/shot-timing/0');
const FILES = ['a', 'm', 's', 'x', 't', 'q'];
const ENCODERS = ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'].map((k) => `ENC ${k}`);
const SECONDS = 10;

dn2Tests('DN2 stock sound and note timing while samples load', 'shot-load-timing', FILES, async (c: Dn2) => {
  const { session, api, log, phase, file, pool, fixtures } = c;
  fs.mkdirSync(OUT, { recursive: true });

  await phase('pattern', async () => {
    await session.client.call('run.mode', { mode: 'paused' });
    await tap(session, 'NO', 300);
    await tap(session, 'RECORD', 200);
    for (let track = 2; track <= 16; track++) {
      await hold(session, 'TRK', true);
      await tap(session, `TRIG ${track}`, 100);
      await hold(session, 'TRK', false, 100);
      for (let step = 1; step <= 16; step++) await tap(session, `TRIG ${step}`, 30);
      await tap(session, 'FX', 100);
      for (const name of ENCODERS) await session.client.inputTurn(encoder(name), 20);
      await wait(session, 200);
    }
    await tap(session, 'RECORD', 500);
  });

  await phase('playing', async () => {
    const frames = async () => (await session.client.call<{ dsp_frames: number }>('status')).dsp_frames;
    const pages = (await pool()).pages;
    await session.client.call('pcm.tap', { action: 'start' });
    await session.client.call('pcm.tap', { action: 'capture', path: path.join(OUT, 'play.wav') });
    const start = await frames();
    await tap(session, 'PLAY', 100);
    await wait(session, 1000);
    const asked = await frames();
    // the requests go in while the emulator is stopped, and are answered while it runs
    const replies = FILES.map((name, i) => (LOADS ? api.add(file(name)) : api.status(i).then(() => i)));
    for (let ms = 0; ms < SECONDS * 1000; ms += 250) await wait(session, 250);
    const answered = await Promise.all(replies);
    const end = await frames();
    await session.client.call('pcm.tap', { action: 'capture_stop' });
    await session.client.call('run.mode', { mode: 'free' });
    const states = LOADS ? await Promise.all(answered.map(async (index) => (await api.status(index)).state)) : [];
    const after = await pool();
    const want = FILES.reduce((n, name) => n + Math.ceil(fixtures[name]!.frames / 2048) * fixtures[name]!.channels, 0);
    expect(states, 'every sample is ready at the end').toEqual(LOADS ? FILES.map(() => 3) : []);
    expect(after.pages - pages, 'pages sent').toBe(LOADS ? want : 0);
    expect(after.errcount, 'pages the receiver rejected').toBe(0);
    fs.writeFileSync(path.join(OUT, 'run.json'), JSON.stringify({ loads: LOADS, start, asked, end, pages: after.pages - pages, dspi: process.env.DIGI_DSPI_LOG }) + '\n');
    log.timing = { loads: LOADS, start, asked, end, pages: after.pages - pages };
  });
});
