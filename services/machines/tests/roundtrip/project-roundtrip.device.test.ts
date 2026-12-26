import { loadPanelProject, savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { defineRoundtrip } from './roundtrip-suite.ts';

/** The DT2 orders A, A, B, A2 (they hold the shorter A, B round trip that a case of its own did before). */
defineRoundtrip({
  name: 'roundtrip-dt2-orders',
  devices: ['dt2'],
  order: ['A', 'A', 'B', 'A2'],
  types: ['test/dyn-dn2:dyn_pluck', 'test/sine:sine'],
  machines: [
    { track: 1, machine: 'test/dyn-dn2:dyn_pluck', hint: 7 },
    { track: 2, machine: 'test/sine:sine', hint: 8 },
  ],
  sets: { A: ['test/dyn-dn2', 'test/sine'], B: ['test/sine'], A2: ['test/sine', 'test/dyn-dn2'] },
}, { savePanelProject, loadPanelProject });
