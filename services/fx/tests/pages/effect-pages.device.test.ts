import { effectPagesSuite } from './effect-pages-suite.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'stock FUNC pixels, the page list words, the strings in firmware format, the kit and DSP words after a knob turn and removal after SELECT and restart (page row codes and parameter records are host-tested: services/fx/tests/contract.rs)',
  modules: ['test/dyn-fx-gain', 'core/services/fx'],
  plusdrive: true,
});

// The page flow on every device, on the link responder, on a card with no machine module. The PCM legs are `effect-pages-pcm-free` and `effect-pages-pcm-removal`.
effectPagesSuite({ legs: [{ name: 'pages', dsp: 'link', machines: [] }] });
