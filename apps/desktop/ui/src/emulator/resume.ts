// Whether opening a workspace resumed its checkpoint, and the one Log line that says so. The controller's load report says what the load
// restored and why it did not resume; this file maps that to text and adds when the document saved the checkpoint.
import type { WorkspaceDocument, WorkspaceResume } from '@digi/workbench-core/host/workspace.ts';
import type { LoadedResume } from '@digi/workbench-core/runtime/runtime.ts';

/** What the open workspace's document says about its checkpoint. */
export interface ResumeFacts {
  resume: WorkspaceResume | null;
}

export const resumeFacts = (document: WorkspaceDocument): ResumeFacts => ({
  resume: document.emulator?.resume ?? null,
});

export type ColdReason =
  | 'no checkpoint'
  | 'checkpoint evicted'
  | 'checkpoint unusable'
  | 'card changed'
  | 'firmware changed'
  | 'core changed'
  /** This one start was asked to boot cold (Cold Boot). */
  | 'resume off'
  /** The workspace has Restore checkpoint off. */
  | 'restore off'
  | 'not supported on this device';

export type ResumeOutcome =
  | { kind: 'resumed'; savedMs?: number }
  /** The pair came from the boot cache of this card, not from a checkpoint: a quick start, and no cold boot. */
  | { kind: 'boot-cache' }
  /** `dropToken`: the card named a checkpoint this load did not use; the controller dropped the name, so the document's record is stale. */
  | { kind: 'cold'; reason: ColdReason; dropToken: boolean };

/** Why a load boots cold without looking for the checkpoint: a Cold Boot of this once, or the workspace's Restore checkpoint setting. */
export type ColdBoot = 'asked' | 'restore-off';

/** The controller's miss reasons (`LoadedResume.reason`) as the Log words them. */
const REASONS: Record<string, ColdReason> = {
  'no-token': 'no checkpoint',
  evicted: 'checkpoint evicted',
  unusable: 'checkpoint unusable',
  card: 'card changed',
  firmware: 'firmware changed',
  core: 'core changed',
  cold: 'resume off',
};

/**
 * `cold`: why the load was asked to boot cold, if it was. `loaded`: the load's own report; none means the load was not a coupled pair, which
 * is all a checkpoint can save (stock, no DSP session, a device with no coupled runtime).
 */
export function resumeOutcome(input: { cold?: ColdBoot; facts?: ResumeFacts; loaded?: LoadedResume }): ResumeOutcome {
  const { cold, facts, loaded } = input;
  const dropToken = !!loaded?.token && loaded.kind !== 'checkpoint';
  if (cold) return { kind: 'cold', reason: cold === 'asked' ? 'resume off' : 'restore off', dropToken };
  if (!loaded) return { kind: 'cold', reason: 'not supported on this device', dropToken };
  if (loaded.kind === 'checkpoint') {
    const saved = facts?.resume ?? undefined;
    return { kind: 'resumed', savedMs: saved?.token === loaded.token ? saved.savedMs : undefined };
  }
  if (loaded.hit) return { kind: 'boot-cache' };
  return { kind: 'cold', reason: (loaded.reason && REASONS[loaded.reason]) || 'no checkpoint', dropToken };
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

/** What the notice strip says of a cold start; `turnOn`: the workspace's setting caused it, so the notice offers to turn it on. */
export interface ColdNotice {
  text: string;
  turnOn?: true;
}

/**
 * The line the notice strip shows when a workspace that saved its running state started cold, and why: only a change the user can know about
 * (the firmware, the core, the checkpoint itself, the workspace's setting). Not for a start that never had a checkpoint, or a Cold Boot.
 */
export function coldNotice(outcome: ResumeOutcome, saved: boolean): ColdNotice | undefined {
  if (outcome.kind !== 'cold' || !saved) return undefined;
  const why: Partial<Record<ColdReason, string>> = {
    'firmware changed': 'firmware changed since the checkpoint',
    'core changed': 'DSP core changed since the checkpoint',
    'card changed': 'card changed since the checkpoint',
    'checkpoint evicted': 'the checkpoint was removed',
    'checkpoint unusable': 'the checkpoint cannot be used',
    'restore off': 'Restore checkpoint is off for this workspace',
  };
  const text = why[outcome.reason];
  if (!text) return undefined;
  return { text: `Started cold: ${text}.`, ...(outcome.reason === 'restore off' && { turnOn: true }) };
}
