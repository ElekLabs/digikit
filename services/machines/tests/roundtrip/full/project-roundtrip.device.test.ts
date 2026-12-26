import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { defineRoundtrip } from '../roundtrip-suite.ts';

/** The DN2 round trip (full tier). */
defineRoundtrip({
  name: 'roundtrip-dn2',
  devices: ['dn2'],
  order: ['A', 'A', 'B', 'A2'],
  types: ['test/dyn-dn2:dyn_pluck'],
  machines: [{ track: 1, machine: 'test/dyn-dn2:dyn_pluck', hint: 5 }],
  sets: { A: ['test/dyn-dn2', 'test/sine'], B: ['test/sine'], A2: ['test/sine', 'test/dyn-dn2'] },
}, { savePanelProject, loadPanelProject });
