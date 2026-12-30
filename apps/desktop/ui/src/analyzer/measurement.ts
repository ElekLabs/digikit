import FFT from 'fft.js';
import { estimateFundamental, hanning, logSpectrum, peak, risingEdge, rms } from '@digi/signal';
import {
  FFT_SIZE,
  MIN_PITCH_CYCLES,
  SPECTRUM_FLOOR,
  type AnalyzerFrame,
  type AnalyzerInput,
  type Meter,
  type Stereo,
} from './frame';

const SPECTRUM_POINTS = 384;

function measure(samples: Float32Array): Meter {
  const top = peak(samples);
  return { peak: top, rms: rms(samples), clipped: top >= 1 };
}

function logSpectrumOf(magnitudes: Float32Array, rate: number) {
  return logSpectrum(magnitudes, rate, FFT_SIZE, SPECTRUM_POINTS, SPECTRUM_FLOOR);
}

export function createAnalyzerMeasurement() {
  const fft = new FFT(FFT_SIZE);
  const input = new Float32Array(FFT_SIZE);
  const output = fft.createComplexArray();
  const magnitudes = new Float32Array(FFT_SIZE / 2 + 1);
  const window = Float32Array.from(hanning(FFT_SIZE));
  const windowGain = window.reduce((sum, sample) => sum + sample, 0);
  let revision = -1;
  let rate = 0;
  let held: Stereo<Float32Array> | null = null;
  let holdRevision = -1;

  function spectrumOf(samples: Float32Array) {
    const mean = samples.reduce((sum, sample) => sum + sample, 0) / FFT_SIZE;
    for (const [index, weight] of window.entries()) {
      const sample = samples[index];
      if (sample === undefined) throw new Error(`the spectrum needs ${FFT_SIZE} samples, got ${samples.length}`);
      input[index] = (sample - mean) * weight;
    }
    fft.realTransform(output, input);
    for (let bin = 0; bin < magnitudes.length; bin++) {
      const gain = bin === 0 || bin === FFT_SIZE / 2 ? 1 : 2;
      magnitudes[bin] = (gain * Math.hypot(output[bin * 2], output[bin * 2 + 1])) / windowGain;
    }
    return {
      plot: logSpectrumOf(magnitudes, rate),
      pitch: estimateFundamental(magnitudes, rate, FFT_SIZE, MIN_PITCH_CYCLES),
    };
  }

  return function analyze(block: AnalyzerInput): AnalyzerFrame {
    if (revision !== block.revision || rate !== block.rate) {
      revision = block.revision;
      rate = block.rate;
      held = null;
    }
    if (holdRevision !== block.holdRevision || !block.hold) {
      holdRevision = block.holdRevision;
      held = null;
    }

    // Each read is contiguous internally. Adjacent reads can overlap or skip samples.
    const count = Math.min(FFT_SIZE, block.left.length, block.right.length);
    const left = block.left.subarray(block.left.length - count);
    const right = block.right.subarray(block.right.length - count);
    const meters: Stereo<Meter> = [measure(left), measure(right)];
    const scopeSize = Math.min(count, Math.round(rate * 0.01));
    const latestScope = count - scopeSize;
    const earliestEdge = Math.max(1, latestScope - scopeSize);
    let edge = -1;
    if (block.trigger && earliestEdge <= latestScope) {
      if (meters[0].peak >= 0.001) edge = risingEdge(left, earliestEdge, latestScope);
      if (edge < 0 && meters[1].peak >= 0.001) edge = risingEdge(right, earliestEdge, latestScope);
    }
    const start = edge < 0 ? latestScope : edge;
    const scope: Stereo<Float32Array> = [left.slice(start, start + scopeSize), right.slice(start, start + scopeSize)];

    let spectrum: Stereo<Float32Array> | null = null;
    let fundamental: Stereo<number | null> = [null, null];
    if (count === FFT_SIZE) {
      const leftSpectrum = spectrumOf(left);
      const rightSpectrum = spectrumOf(right);
      spectrum = [leftSpectrum.plot, rightSpectrum.plot];
      fundamental = [leftSpectrum.pitch, rightSpectrum.pitch];
      if (block.hold) {
        held ??= [
          new Float32Array(SPECTRUM_POINTS).fill(SPECTRUM_FLOOR),
          new Float32Array(SPECTRUM_POINTS).fill(SPECTRUM_FLOOR),
        ];
        for (const channel of [0, 1] as const) {
          const kept = held[channel];
          // a point not yet held is at the floor, the value the hold starts from
          for (const [point, level] of spectrum[channel].entries()) {
            kept[point] = Math.max(kept[point] ?? SPECTRUM_FLOOR, level);
          }
        }
      }
    }
    return {
      rate,
      meters,
      scope,
      triggered: edge >= 0,
      spectrum,
      heldSpectrum: held && [held[0].slice(), held[1].slice()],
      fundamental,
    };
  };
}
