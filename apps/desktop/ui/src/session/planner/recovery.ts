// What an open does with the work its working folder holds that the saved folder lacks (the recovery copy): offer it when it is newer, delete
// it when the folder was saved since. The unsaved slot has its own working state and is never offered one.
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { recoveryOffer } from '../../workspace/workspace-decisions';
import type { Step } from '../plan';
import type { SessionFacts } from '../session-state';

/** The steps after `setDocument` of the opened `workspace`. */
export function recoverySteps(facts: SessionFacts, workspace: SavedWorkspace): Step[] {
  if (workspace.root === facts.slotRoot) return [];
  switch (recoveryOffer(workspace.recovery)) {
    case 'offer':
      return [{ kind: 'offerRecovery', offer: workspace.recovery! }];
    case 'discard':
      return [{ kind: 'discardWorking', id: workspace.document.id }];
    case 'none':
      return [];
  }
}
