import { expect, test } from 'vitest';
import {
  coldNotice,
  resumable,
  resumeFacts,
  resumeLine,
  resumeOutcome,
  type ResumeFacts,
} from '../src/emulator/resume';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { LoadedResume } from '@digi/workbench-core/runtime/runtime.ts';

const main = 'm'.repeat(64);
const saved = { overlay: 'c1', token: 't1', main, core: 'core-a', savedMs: new Date(2026, 11, 2, 9, 5).getTime() };
const facts: ResumeFacts = { resume: saved };
const report = (over: Partial<LoadedResume>): LoadedResume => ({
  hit: false,
  kind: null,
  token: null,
  reason: null,
  main,
  core: 'core-a',
  ...over,
});

test.each([
  [
    'a checkpoint hit resumes it, with the time it was saved',
    { on: true, facts, loaded: report({ hit: true, kind: 'checkpoint', token: 't1' }) },
    'Resumed from checkpoint (saved 09:05)',
  ],
  [
    'a hit of the ready pair of the card is no checkpoint and no cold boot',
    { on: true, facts, loaded: report({ hit: true, kind: 'ready' }) },
    'Started from the boot cache (no checkpoint)',
  ],
  [
    'a ready pair under a token the controller found no checkpoint for is not a resume',
    { on: true, facts, loaded: report({ hit: true, kind: 'ready', token: 't1' }) },
    'Started from the boot cache (no checkpoint)',
  ],
  [
    'the pref off is why it boots',
    { on: false, facts, loaded: report({ hit: true, kind: 'ready' }) },
    'Cold boot: resume off',
  ],
  [
    'a load that is no coupled pair cannot resume',
    { on: true, facts, loaded: undefined },
    'Cold boot: not supported on this device',
  ],
  ['a card with no token', { on: true, facts, loaded: report({ reason: 'no-token' }) }, 'Cold boot: no checkpoint'],
  [
    'a token whose entry is gone',
    { on: true, facts, loaded: report({ token: 't1', reason: 'evicted' }) },
    'Cold boot: checkpoint evicted',
  ],
  [
    'an entry the load could not use',
    { on: true, facts, loaded: report({ token: 't1', reason: 'unusable' }) },
    'Cold boot: checkpoint unusable',
  ],
  [
    'a card that is another one',
    { on: true, facts, loaded: report({ token: 't1', reason: 'card' }) },
    'Cold boot: card changed',
  ],
  [
    'another MAIN',
    { on: true, facts, loaded: report({ token: 't1', reason: 'firmware' }) },
    'Cold boot: firmware changed',
  ],
  [
    'another SHARC core',
    { on: true, facts, loaded: report({ token: 't1', reason: 'core' }) },
    'Cold boot: core changed',
  ],
  [
    'a load asked to boot',
    { on: true, facts, loaded: report({ token: 't1', reason: 'cold' }) },
    'Cold boot: resume off',
  ],
  [
    'a reason this build does not know',
    { on: true, facts, loaded: report({ reason: 'later' }) },
    'Cold boot: no checkpoint',
  ],
] as const)('%s', (_name, input, line) => {
  expect(resumeLine(resumeOutcome(input))).toBe(line);
});

test('the document record is stale exactly when the card named a checkpoint the load did not use', () => {
  const stale = (input: Parameters<typeof resumeOutcome>[0]) => {
    const outcome = resumeOutcome(input);
    return outcome.kind === 'cold' && outcome.dropToken;
  };
  expect(stale({ on: true, facts, loaded: report({ token: 't1', reason: 'evicted' }) })).toBe(true);
  expect(stale({ on: false, facts, loaded: report({ token: 't1', reason: 'cold' }) })).toBe(true);
  expect(stale({ on: true, facts, loaded: report({ reason: 'no-token' }) })).toBe(false);
  expect(resumeOutcome({ on: true, facts, loaded: report({ hit: true, kind: 'checkpoint', token: 't1' }) }).kind).toBe(
    'resumed',
  );
});

test('the saved running state counts only while the card is the overlay it was saved with', () => {
  const emulator = { card: { checkpoint: 'c1' }, resume: saved };
  const document = { emulator } as unknown as WorkspaceDocument;
  const with_ = (change: object) => ({ emulator: { ...emulator, ...change } }) as unknown as WorkspaceDocument;
  expect(resumable(document)).toBe(saved);
  expect(resumable(with_({ card: { checkpoint: 'c2' } }))).toBeUndefined();
  expect(resumable(with_({ resume: undefined }))).toBeUndefined();
  expect(resumeFacts(with_({ resume: undefined }))).toEqual({ resume: null });
  expect(resumeFacts({} as WorkspaceDocument)).toEqual({ resume: null });
});

test('the notice strip says why a workspace that saved its running state started cold, and nothing else', () => {
  const cold = (loaded: LoadedResume) => resumeOutcome({ on: true, facts, loaded });
  expect(coldNotice(cold(report({ reason: 'firmware' })), true)).toBe(
    'Started cold: firmware changed since the checkpoint.',
  );
  expect(coldNotice(cold(report({ reason: 'core' })), true)).toContain('DSP core');
  expect(coldNotice(cold(report({ reason: 'firmware' })), false), 'no checkpoint was saved').toBeUndefined();
  expect(coldNotice(cold(report({ reason: 'no-token' })), true)).toBeUndefined();
  expect(coldNotice(resumeOutcome({ on: false, facts }), true), 'the user asked for a cold boot').toBeUndefined();
  expect(coldNotice({ kind: 'resumed' }, true)).toBeUndefined();
});
