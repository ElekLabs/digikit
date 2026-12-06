# @digi/signal

Pure functions on sample arrays, for the sound checks, the device tests and the workbench analyzer. No dependency on another `@digi`
package; callers import from `@digi/signal`.

| File | Functions |
| --- | --- |
| `level.ts` | `peak`, `peakScaled`, `peakBetween`, `peakWithin`, `mean`, `rms`, `windowRms`, `dbfs` |
| `onset.ts` | `onset`, `stereoOnset` |
| `tone.ts` | `projectTone`, `amplitudeAt` (Hann window, `number[]`), `toneAmplitude`, `peakTone` (rectangular window, Goertzel sum) |
| `pitch.ts` | `upwardCrossings`, `lineSlope`, `pitchByCrossings`, `pitchByBandpass` |
| `fft.ts`, `window.ts` | `fft` (any length), `hanning` |
| `decay.ts`, `phase.ts`, `difference.ts` | `blockRms`, `decayTime`, `phaseDrift`, `maxAbsDiff` |
| `spectrum.ts` | `frequencyAt`, `risingEdge`, `estimateFundamental`, `logSpectrum` (the analyzer's display math) |
| `wave.ts` | `parseWave`, `validateWave`, `parseFloatWav`, `floatWavSamples`, `wavBytes` (read and write on `Buffer`) |
| `float-wav.ts` | `floatWav`, `stereoPcmWav` (build a float32 WAV; no Node API) |
| `rate.ts` | `FS`, the 48 kHz of the rendered signals |

Where two callers computed the same thing differently, both are kept with a doc line on how they differ: `peakBetween` (clips the window) and
`peakWithin` (throws outside the signal); `toneAmplitude` and `projectTone`; `onset` and `stereoOnset`; `parseFloatWav` and `floatWavSamples`.

Tests sit in `tests/`: `mise run test:changed` runs them with the rest of a change, or `pnpm exec vitest run --config vitest.host.config.ts --project signal`.
