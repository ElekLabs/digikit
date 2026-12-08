// What the staging steps of a plan produced, for the later step that names it: a built workspace (`create`, `saveAs`, `openSlot`,
// `resetSlot`) waits for its `setDocument`, a built card for its edit, a copied DSP report for its edit. One per run; the executor makes it
// and hands it to every step, so no step reaches another's result any other way.
import type { SavedWorkspace, WorkspaceHost, WorkspaceWritten } from '@digi/workbench-core/host/workspace.ts';

export type EmulatorAdded = Awaited<ReturnType<WorkspaceHost['addEmulator']>>;

export interface StagedResults {
  create: SavedWorkspace;
  saveAs: SavedWorkspace;
  openSlot: SavedWorkspace;
  resetSlot: SavedWorkspace;
  /** The base hash of the card a Replace built. */
  replacedBase: string;
  /** The emulator section Set Up Emulator built. */
  addedEmulator: EmulatorAdded;
  /** The folder the DSP report was copied to. */
  dspReport: string;
  /** What the last persist wrote (its machine fields). */
  persisted: WorkspaceWritten;
}

export function createStaged() {
  const results = new Map<keyof StagedResults, unknown>();
  return {
    put<K extends keyof StagedResults>(key: K, value: StagedResults[K]) {
      results.set(key, value);
    },
    /** The result the plan promised. A missing one is the planner's bug. */
    take<K extends keyof StagedResults>(key: K): StagedResults[K] {
      if (!results.has(key)) throw new Error(`The staged ${key} is missing.`);
      return results.get(key) as StagedResults[K];
    },
  };
}

export type Staged = ReturnType<typeof createStaged>;
