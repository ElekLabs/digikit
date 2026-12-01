// Whether opening a workspace resumed its checkpoint, and the one Log line that says so. The facts are the document's (what the last
// checkpoint was made on) and the controller's (what this load keyed its saved pair by, and whether it restored one); a load never
// guesses, it compares.
import type { WorkspaceDocument, WorkspaceResume } from '@digi/workbench-core/host/workspace.ts';
import type { LoadedResume } from '@digi/workbench-core/runtime/runtime.ts';

/** What the open workspace's document says about its checkpoint. */
export interface ResumeFacts {
  resume: WorkspaceResume | null;
  checkpoint: string | null;
}

export const resumeFacts = (document: WorkspaceDocument): ResumeFacts => ({
  resume: document.resume ?? null,
  checkpoint: document.checkpoint,
});

/** The document's saved running state, while the card is still the overlay it was saved with. */
export const resumable = (document: WorkspaceDocument): WorkspaceResume | undefined =>
  document.resume && document.resume.overlay === document.checkpoint ? document.resume : undefined;

export type ColdReason =
  | 'no checkpoint'
  | 'card changed'
  | 'firmware changed'
  | 'core changed'
  | 'resume off'
  | 'not supported on this device';

export type ResumeOutcome =
  | { kind: 'resumed'; savedMs?: number }
  /** The pair came from the boot cache of this card, not from a checkpoint: a quick start, and no cold boot. */
  | { kind: 'boot-cache' }
  | { kind: 'cold'; reason: ColdReason };

/**
 * `on`: the Resume pref (a one-shot Cold boot counts as off). `loaded`: the load's own report; none means the load was not a coupled pair, which
 * is all a checkpoint can save (stock, no DSP session, a device with no coupled runtime).
 */
export function resumeOutcome(input: { on: boolean; facts?: ResumeFacts; loaded?: LoadedResume }): ResumeOutcome {
  const { on, facts, loaded } = input;
  if (!on) return { kind: 'cold', reason: 'resume off' };
  if (!loaded) return { kind: 'cold', reason: 'not supported on this device' };
  const saved = facts?.resume ?? undefined;
  if (loaded.hit) {
    if (!loaded.token) return { kind: 'boot-cache' };
    return { kind: 'resumed', savedMs: saved?.token === loaded.token ? saved.savedMs : undefined };
  }
  if (!saved) return { kind: 'cold', reason: 'no checkpoint' };
  if (saved.overlay !== facts!.checkpoint) return { kind: 'cold', reason: 'card changed' };
  if (saved.main !== loaded.main) return { kind: 'cold', reason: 'firmware changed' };
  if (saved.core !== loaded.core) return { kind: 'cold', reason: 'core changed' };
  // the card named its checkpoint and the key still missed: the card moved on since (a reload keeps the live card), or the state is gone
  return { kind: 'cold', reason: loaded.token ? 'card changed' : 'no checkpoint' };
}

const two = (n: number) => String(n).padStart(2, '0');
const clock = (ms: number) => `${two(new Date(ms).getHours())}:${two(new Date(ms).getMinutes())}`;

/** The Log line of an open. */
export function resumeLine(outcome: ResumeOutcome): string {
  if (outcome.kind === 'resumed')
    return outcome.savedMs === undefined
      ? 'Resumed from checkpoint'
      : `Resumed from checkpoint (saved ${clock(outcome.savedMs)})`;
  if (outcome.kind === 'boot-cache') return 'Started from the boot cache (no checkpoint)';
  return `Cold boot: ${outcome.reason}`;
}
