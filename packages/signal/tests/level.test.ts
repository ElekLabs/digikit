import { describe, expect, it } from 'vitest';
import {
  dbfs,
  onset,
  peak,
  peakBetween,
  peakScaled,
  peakTone,
  peakWithin,
  rms,
  stereoOnset,
  toneAmplitude,
  windowRms,
} from '../src/index.ts';

const sine = (hz: number, n: number, amp = 1) =>
  Float32Array.from({ length: n }, (_, i) => amp * Math.sin((2 * Math.PI * hz * i) / 48000));

describe('level', () => {
  it('reads the peak of a window clipped to the signal, or refuses a window outside it', () => {
    const x = Float64Array.of(0.1, -0.5, 0.25, 0.3);
    expect(peak(x)).toBe(0.5);
    expect(peakBetween(x, -4, 3)).toBe(0.5);
    expect(peakBetween(x, 2, 99)).toBe(0.3);
    expect(peakBetween(x, 9, 12)).toBe(0);
    expect(peakWithin(x, 2, 4)).toBe(0.3);
    expect(() => peakWithin(x, 2, 5)).toThrow('outside the PCM');
    expect(() => peakWithin(x, 2, 2)).toThrow('outside the PCM');
    expect(peakScaled(x, 2, -2)).toBe(1);
  });

  it('takes the RMS of the first n samples and of each full window', () => {
    expect(rms(Float32Array.of(3, 4, 99), 2)).toBeCloseTo(Math.sqrt(12.5), 12);
    expect(windowRms(Float32Array.of(1, 1, 2, 2, 3), 2)).toEqual([1, 2]);
    expect(windowRms(Float32Array.of(1, 1, 2, 2), 2)).toEqual([1]);
  });

  it('gives decibels full scale', () => {
    expect(dbfs(0.5)).toBeCloseTo(-6.0206, 4);
    expect(dbfs(0)).toBe(-Infinity);
  });
});

describe('onset', () => {
  it('finds the first sample or frame above the threshold', () => {
    expect(onset(Float32Array.of(0, 0.001, -0.5), 0.01)).toBe(2);
    expect(onset(Float32Array.of(0, 0.001), 0.01)).toBe(-1);
    expect(stereoOnset(Float32Array.of(0, 0, 0.5, 0), Float32Array.of(0, 0.5, 0, 0), 0.01)).toBe(1);
    expect(stereoOnset(Float32Array.of(0.5, 0, 0), Float32Array.of(0, 0, 0), 0.01, 1)).toBe(-1);
  });
});

describe('toneAmplitude', () => {
  it('measures a sine at its own frequency and little at another', () => {
    const x = sine(1000, 48000, 0.25);
    expect(toneAmplitude(x, 1000, 0, 48000)).toBeCloseTo(0.25, 4);
    expect(toneAmplitude(x, 1500, 0, 48000)).toBeLessThan(0.001);
  });

  it('finds a sine a few cents off a nominal frequency', () => {
    const found = peakTone(sine(1010, 48000, 0.25), 1000, 0, 48000);
    expect(found.hz).toBeCloseTo(1010, 0);
    expect(found.amp).toBeCloseTo(0.25, 2);
  });
});
