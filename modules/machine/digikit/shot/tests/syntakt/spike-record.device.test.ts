// SPIKE (throwaway): which words of the DSP reply record (the ColdFire copy) stay zero while the stock engine runs.
import fs from 'node:fs';
import { word, waitClock } from '@digi/test-support';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { sendCc, sendNote, sendNoteOff } from '@digi/regression/runtime/midi.ts';

const OUT = process.env.SPIKE_OUT ?? '/tmp/spike-playhead';
const COPY = { dt2: 0x8000488c, dn2: 0x800053a4 } as const;
const WORDS = 0xabc / 4;
const SEND_CC = { dt2: [84, 85, 12], dn2: [30, 31, 29] } as const;

runtimeTests('spike: reply record words', async (rt) => {
  const device = rt.session.options.device as 'dt2' | 'dn2';
  fs.mkdirSync(OUT, { recursive: true });
  const base = COPY[device];
  const stats: Record<string, { nz: number[]; vals: Map<number, number>[]; n: number }> = {};
  async function sampleFor(scenario: string, ms: number, stepMs: number, during?: (i: number) => Promise<void>) {
    const s = (stats[scenario] ??= { nz: new Array(WORDS).fill(0), vals: Array.from({ length: WORDS }, () => new Map()), n: 0 });
    for (let t = 0, i = 0; t < ms; t += stepMs, i++) {
      if (during) await during(i);
      for (let k = 0; k < WORDS; k++) {
        const v = (await word(rt.session, base + 4 * k)) >>> 0;
        if (v !== 0) s.nz[k]!++;
        const m = s.vals[k]!;
        if (m.size < 12 || m.has(v)) m.set(v, (m.get(v) ?? 0) + 1);
      }
      s.n++;
      await waitClock(rt.clock, stepMs);
    }
  }
  await waitClock(rt.clock, 2000);
  await sampleFor('idle', 3000, 100);
  for (let ch = 1; ch <= 8; ch++) await sendNote(rt, ch, 48 + ch * 3, 110);
  await sampleFor('notes8', 3000, 100);
  for (let ch = 1; ch <= 8; ch++) for (const cc of SEND_CC[device]) await sendCc(rt, ch, cc, 127);
  for (let ch = 1; ch <= 8; ch++) { await sendNoteOff(rt, ch, 48 + ch * 3); await sendNote(rt, ch, 52 + ch * 3, 120); }
  await sampleFor('sends', 3000, 100);
  let cc = 70;
  await sampleFor('sweep', 4000, 100, async (i) => {
    for (const ch of [1, 2, 3]) for (const c of [cc, cc + 1, cc + 2, 74, 75, 76, 16, 17, 18, 19]) await sendCc(rt, ch, c, (i * 9 + c) % 128);
    cc = 70 + ((i * 3) % 40);
  });
  const out: any = {};
  for (const [name, s] of Object.entries(stats))
    out[name] = { n: s.n, nz: s.nz, vals: s.vals.map((m) => [...m.entries()].slice(0, 6)) };
  fs.writeFileSync(`${OUT}/record-${device}.json`, JSON.stringify(out));
}, { dsp: 'sharc', devices: ['dt2', 'dn2'] });
