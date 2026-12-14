// A target of a workspace: where its work runs. A workspace declares the targets it has (an emulator section, a device), and each is one object behind
// this interface, so the planner, the writer and the steps ask the target instead of branching on its kind. The planner reads `facts()` (plain data);
// the executor's steps call `attach`; a write asks `capture` what the target gives it.
import type { WorkspaceCapture } from '@digi/workbench-core/host/workspace.ts';
import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import type { StaleModules } from '@digi/workbench-core/modules/stale-modules.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';

/** What a target tells the planner of itself, as plain data. */
export interface TargetFacts {
  /** The open workspace declares this target (an emulator section; a device on a port). */
  declared: boolean;
  /** The app's selected target is of this kind. */
  selected: boolean;
  /** The target has something to let go of: a card that runs or starts. A leave stops it. */
  active: boolean;
  /** A start or reload is under way: the target has no running state to give a write. */
  booting: boolean;
}

/**
 * What the native side kept through a restart of the page, as the emulator target saw it: a boot of the previous page still under way, and the
 * card that boot loads or the emulator runs when it is a workspace's mount (`workspace`, `base`: whose; `path`: where).
 */
export interface NativeFacts {
  booting: boolean;
  card?: { path: string; workspace: string; base: string };
}

/** Where a target is in its own life: not running, starting (a boot or a reload runs), or running. */
export type Lifecycle = 'stopped' | 'starting' | 'running';

/** The emulator's facts: the common ones, its lifecycle, what the native side holds, and what the runtime refused. */
export type EmulatorFacts = TargetFacts & {
  lifecycle: Lifecycle;
  native: NativeFacts;
  /** The card's modules the runtime refused as built for another runtime or ABI after the last boot (`target/stale-modules.ts`). */
  staleModules: StaleModules;
};

/** What a run gives a verb: the job it runs in, and the line it adds to the status bar. */
export interface TargetRun {
  job: JobHandle | undefined;
  notice(text: string): void;
}

/** What a write takes from a target: the capture mode it can give, and the card to read it from. */
export interface TargetCapture {
  capture: WorkspaceCapture;
  card?: string;
}

export interface WorkspaceTarget {
  readonly kind: 'emulator' | 'device';
  /** The app's `target` is this one's (the emulator, or a MIDI port). */
  owns(target: Target): boolean;
  /** What the planner reads of the target now. */
  facts(): TargetFacts;
  /** What a write of `mode` takes from the target: the emulator gives its card (and its running state, when the mode asks for it); a device gives nothing. */
  capture(mode: WorkspaceCapture): TargetCapture;
  /** Make `target` (one this owns) the app's selected target: the emulator selects itself; a device opens its MIDI port. A failure is the caller's. */
  attach(target: Target): Promise<void>;
}
