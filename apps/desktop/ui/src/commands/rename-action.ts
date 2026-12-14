// The Rename action: it opens the Workspace menu's popover, which takes the name; the
// planner still says where it is enabled.
import type { Command } from '../session/command';
import type { Explained } from '../session/planner';
import type { ActionOwner } from './command-router';

/** The question put to the planner for Rename: the name comes from the popover, so it has none yet. */
const RENAME: Command = { kind: 'rename', name: '' };

export function renameAction(session: { explain(command: Command): Explained }, open: () => void): ActionOwner {
  return {
    state: () => {
      const { enabled, reason } = session.explain(RENAME);
      return { enabled, ...(reason && { reason }) };
    },
    run: open,
  };
}
