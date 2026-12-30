// The layout's commands for the router: the pane toggles (check items) and the two layout commands. The layout owner (layout.ts) knows
// nothing of commands.
import type { LayoutOwner } from '../layout/layout';
import type { ActionOwner } from './command-router';
import type { CommandId } from './command-table';

const toggle = (shown: () => boolean, flip: () => void): ActionOwner => ({
  state: () => ({ enabled: true, checked: shown() }),
  run: flip,
});
const action = (run: () => void): ActionOwner => ({ state: () => ({ enabled: true }), run });

export function layoutActions(layout: LayoutOwner) {
  return {
    sidebar: toggle(layout.sidebarOpen, layout.toggleSidebar),
    instruments: toggle(layout.open, layout.toggle),
    inspector: toggle(layout.inspectorOpen, layout.toggleInspector),
    'midi-controller': toggle(
      () => layout.shows('MIDI'),
      () => (layout.shows('MIDI') ? layout.setOpen(false) : layout.show('MIDI')),
    ),
    'use-layout-default': action(layout.saveDefault),
    'reset-layout': action(layout.reset),
  } satisfies Partial<Record<CommandId, ActionOwner>>;
}
