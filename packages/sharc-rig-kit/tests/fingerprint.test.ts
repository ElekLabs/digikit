import { describe, expect, it } from 'vitest';
import { BANDS, fingerprint } from '../src/fingerprint.ts';
import { wavBytes } from '@digi/signal';
import { Raster, plotPng } from '../src/plot.ts';

const N = 6000;
/** a decaying mix of three tones with a little deterministic noise, as float32 words */
const signal = (): number[] => {
  let seed = 12345;
  const noise = () => ((seed = (Math.imul(seed, 1103515245) + 12345) >>> 0) / 2 ** 32 - 0.5) * 2e-3;
  return Array.from({ length: N }, (_, i) => {
    const t = i / 48000;
    const env = Math.exp(-t * 12);
    return Math.fround(
      env *
        (0.5 * Math.sin(2 * Math.PI * 220 * t) +
          0.2 * Math.sin(2 * Math.PI * 3000 * t) +
          0.1 * Math.sin(2 * Math.PI * 9000 * t)) +
        noise(),
    );
  });
};

describe('fingerprint', () => {
  it('is stable: the same output gives the same numbers, also after a JSON round trip', () => {
    const x = signal();
    const a = fingerprint(x);
    expect(fingerprint(x)).toEqual(a);
    expect(JSON.parse(JSON.stringify(a))).toEqual(a);
    expect([a.rms.length, a.bandDb.length, a.bandHz.length, a.samples]).toEqual([Math.floor(N / 32), BANDS, BANDS, N]);
    expect(a.onset).toBe(0);
  });

  it('puts the energy of a tone in its band', () => {
    const tone = Array.from({ length: 4800 }, (_, i) => Math.fround(0.5 * Math.sin((2 * Math.PI * 1000 * i) / 48000)));
    const f = fingerprint(tone);
    const top = f.bandDb.indexOf(Math.max(...f.bandDb));
    expect(Math.abs(f.bandHz[top]! / 1000 - 1)).toBeLessThan(0.06);
  });
});

describe('files', () => {
  it('writes a PNG of the plot and a float WAV', () => {
    const png = plotPng('t', 'v', signal(), signal());
    expect(png.subarray(1, 4).toString()).toBe('PNG');
    expect(png.readUInt32BE(16)).toBe(1400);
    expect(new Raster(2, 2).png().length).toBeGreaterThan(30);
    const wav = Buffer.from(wavBytes([0, 1]));
    expect([wav.subarray(0, 4).toString(), wav.readUInt16LE(20), wav.length]).toEqual(['RIFF', 3, 52]);
  });
});
