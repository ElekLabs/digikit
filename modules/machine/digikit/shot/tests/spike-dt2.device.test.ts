// SPIKE (throwaway): the same measurements as syntakt/spike-playhead and spike-words on the Digitakt II (SHOT on the SHARC voice).
import fs from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { emulatorClock, encoder, repoRoot, waitClock, word } from '@digi/test-support';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { planSymbol, prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { deviceProfile } from '@digi/regression/runtime/device-data.ts';
import { storedKnobWord } from '@digi/regression/runtime/machine-list.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { sendCc } from '@digi/regression/runtime/midi.ts';
import { grid } from '@digi/regression/runtime/glyph-screen.ts';
import { trackApi, selectDynamicMachine, wav } from './shot-support.ts';

const OUT = process.env.SPIKE_OUT ?? '/tmp/spike-playhead';
const MS = 132_000;
const FOLDER = 'KICKS';
const BOX = { w: 22, h: 17, slotDx: 76 } as const;
const overlayDrawn = (screen: boolean[][]) => {
  for (let y = 0; y + BOX.h <= screen.length; y++)
    for (let x = 0; x + BOX.w + BOX.slotDx <= screen[0]!.length; x++) {
      const frame = (ox: number) =>
        screen[y]!.slice(x + ox, x + ox + BOX.w).every(Boolean) && screen[y + BOX.h - 1]!.slice(x + ox, x + ox + BOX.w).every(Boolean);
      if (frame(0) && frame(BOX.slotDx)) return true;
    }
  return false;
};

runtimeTests(
  'spike dt2: wave page redraw cost, latency and fine words',
  async (rt) => {
    fs.mkdirSync(OUT, { recursive: true });
    const { session, dk } = rt;
    const artifacts = liveArtifacts(session, 'spike-dt2');
    const api = trackApi(rt);
    const ui = panelKeys(rt);
    const clock = emulatorClock(session);
    const device = 'dt2' as const;
    const profile = deviceProfile(device);
    const slots = profile.adapter!.machine!.param_slots!;
    const POS = { smp: slots[0]!, start: slots[1]!, end: slots[2]!, play: slots[3]! };
    await installWithDebug(rt, 'digikit/shot', 'test/track-select', 'test/stock-pool');
    const plan = await prepareRuntimePlan(session, artifacts, ['_dv_params']);
    await selectDynamicMachine(rt, artifacts);
    await ui.settle(2500);
    const sample = await Sample.create(Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    await backend.put(FOLDER, prepareUpload(sample, 'K1.wav', wav(3, [440, 660])));
    const sel = await api.select(`/${FOLDER}/K1`, 0);
    const log: Record<string, unknown> = { select: sel, POS };
    for (let i = 0; i < 40 && (await api.status(0)).state !== 3; i++) await waitClock(clock, 250);
    log.poolState = (await api.status(0)).state;
    const elapsed = async () => Number(((await session.status()) as any).elapsed);
    const advance = async (ms: number) => void (await session.client.runUntil({ elapsed: (await elapsed()) + Math.round(ms * MS) }));
    const screen = () => grid(session);
    // page 1 has the overlay boxes; the SRC key walks the pages
    const toPage = async (wave: boolean) => {
      for (let i = 0; i < 4; i++) {
        await waitClock(clock, 600);
        if (overlayDrawn(await screen()) !== wave) return;
        await ui.tap('SRC', 400);
      }
      throw new Error('page not reached');
    };
    await ui.tap('TRIG 1', 300);
    await ui.settle(600);
    await toPage(true);
    await waitClock(clock, 1500);
    // ---------------- A ----------------
    const rounds: any[] = [];
    const stepMs = 0.5;
    const latency = async (act: () => Promise<unknown>, read: () => Promise<unknown>, maxMs = 300) => {
      const before = await read();
      const e0 = await elapsed();
      await act();
      for (let k = 1; k <= maxMs / stepMs; k++) {
        await session.client.runUntil({ elapsed: e0 + Math.round(k * stepMs * MS) });
        if ((await read()) !== before) return k * stepMs;
      }
      return null;
    };
    const startWord = () => storedKnobWord(rt, device, 1, POS.start);
    const srcKey = session.key('SRC');
    for (let r = 0; r < 14; r++) {
      const round: any = { r, t0_ms: (await elapsed()) / MS };
      await rpc(session, 'cf.profile', { enable: true, core: 'main' });
      const e0 = await elapsed();
      await waitClock(clock, 2000);
      const e1 = await elapsed();
      const prof = await rpc<any>(session, 'cf.profile', { core: 'main' });
      round.window_ms = (e1 - e0) / MS;
      round.prof_keys = Object.keys(prof);
      if (r === 0) round.prof_full = prof;
      round.paths = prof.paths;
      round.pcs = (prof.pc_samples ?? []).slice(0, 400);
      round.idle = { idle_pc: prof.idle_pc, host_ns: prof.host_ns, icount: prof.icount };
      await rpc(session, 'cf.profile', { enable: false, core: 'main' });
      await rpc(session, 'run.mode', { mode: 'paused' });
      round.turn = await latency(() => session.client.inputTurn(encoder('ENC E'), 1), startWord);
      await advance(100);
      if (r % 3 === 1) {
        round.key = await latency(() => session.client.inputButton(srcKey, true), () => session.client.frameHash());
        await advance(80);
        await session.client.inputButton(srcKey, false);
        await advance(1100);
        round.key_back = await latency(() => session.client.inputButton(srcKey, true), () => session.client.frameHash());
        await advance(80);
        await session.client.inputButton(srcKey, false);
        await advance(300);
      }
      round.t1_ms = (await elapsed()) / MS;
      await rpc(session, 'run.mode', { mode: 'free' });
      rounds.push(round);
    }
    fs.writeFileSync(`${OUT}/dt2.rounds.json`, JSON.stringify(rounds));
    // ---------------- B ----------------
    await toPage(false);
    const hx = (n: number) => '0x' + n.toString(16);
    const stored = async () => ({ start: hx(await startWord()), end: hx(await storedKnobWord(rt, device, 1, POS.end)) });
    log.before = await stored();
    await ui.tap('PUSH D', 600); // the hacked click sets START and END
    await waitClock(clock, 600);
    log.afterSet = await stored();
    const txFrame = 0x80005348;
    const txWord = async (j: number) => {
      const at = txFrame + 2 * (0x6d + 48 * 0 + j + 2 * (j >> 2));
      const w = await word(session, at & ~3);
      return (at & 2 ? w & 0xffff : w >>> 16) >>> 0;
    };
    const voiceParams = async () => {
      const peek = await memory(session).dsp(planSymbol(plan, '_dv_params'), 20);
      const b = Buffer.from(peek.hex, 'hex');
      return { unknown: peek.unknown, words: [0, 1, 2, 3, 4].map((i) => hx(b.readUInt32LE(4 * i))) };
    };
    const held = async (during: () => Promise<unknown>) => {
      await session.client.inputButton(session.key('TRIG 1'), true);
      try {
        await ui.settle(300);
        return await during();
      } finally {
        await session.client.inputButton(session.key('TRIG 1'), false);
      }
    };
    log.heldTrig = await held(async () => ({ tx_start: hx(await txWord(POS.start)), tx_end: hx(await txWord(POS.end)), dv: await voiceParams() }));
    // LFO 1 of track 1 on START: DEST = the Sound array index of START's word, DEPTH 0 (CC 64), then small
    const fm = profile.modules!.frame!;
    const soundIndex = fm.mirror_base + POS.start + (fm.gap ?? 0) * Math.floor(POS.start / fm.group!);
    log.soundIndex = soundIndex;
    await sendCc(rt, 1, 105, soundIndex);
    await sendCc(rt, 1, 109, 64);
    await waitClock(clock, 800);
    log.lfoDepth0 = await held(async () => ({ stored: await stored(), dv: await voiceParams() }));
    await sendCc(rt, 1, 109, 66);
    await waitClock(clock, 800);
    log.lfoDepthSmall = await held(async () => {
      const seen: string[] = [];
      for (let i = 0; i < 24; i++) { seen.push((await voiceParams()).words[1]!); await waitClock(clock, 20); }
      return { stored: await stored(), dvStart: seen };
    });
    fs.writeFileSync(`${OUT}/words-dt2.json`, JSON.stringify(log, null, 1));
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
