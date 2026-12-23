import { SINE } from '@digi/regression/runtime/fixtures.ts';
import { effectPagesSuite } from './effect-pages-suite.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware: "stock PCM: the free kit indices do not change stock FX audio (only the DSP's audio shows it)",
  devices: ['dt2'],
  dsp: 'sharc',
  modules: ['test/dyn-fx-gain', 'test/sine', 'core/services/fx', 'core/services/machines'],
  incidental: [
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host the fixtures need; the machines service is not exercised here',
    },
  ],
  plusdrive: true,
});

// The DSP's audio: stock FX audio is unchanged by writes to the free kit indices. The other device runs this check in `effect-pages-pcm-removal`.
effectPagesSuite({ legs: [{ name: 'free indices PCM', dsp: 'sharc', machines: [SINE] }], devices: ['dt2'] });
