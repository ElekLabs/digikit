import { SINE } from '@digi/regression/runtime/fixtures.ts';
import { effectPagesSuite } from './effect-pages-suite.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'stock PCM after the effect is removed equals the stock capture bit for bit; one device suffices: the removal path is device-independent (Em 2026-12-13)',
  devices: ['dn2'],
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

// The DSP's audio: the free-index check, then the stock audio after the effect is removed, bit for bit. One device suffices: the removal path is device-independent (Em 2026-12-13).
effectPagesSuite({ legs: [{ name: 'free indices PCM', dsp: 'sharc', machines: [SINE], removalPcm: true }], devices: ['dn2'] });
