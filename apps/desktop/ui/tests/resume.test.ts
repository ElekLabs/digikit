import { expect, test } from 'vitest';
import { resumable, resumeFacts, resumeLine, resumeOutcome, type ResumeFacts } from '../src/emulator/resume';
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';

const main = 'm'.repeat(64);
const loaded = { hit: false, token: 't1', main, core: 'core-a' };
const saved = { overlay: 'c1', token: 't1', main, core: 'core-a', savedMs: new Date(2026, 11, 2, 9, 5).getTime() };
const facts: ResumeFacts = { resume: saved, checkpoint: 'c1' };

test.each([
  [
    'a hit on the checkpoint the card names resumes it, with the time it was saved',
    { on: true, facts, loaded: { ...loaded, hit: true } },
    'Resumed from checkpoint (saved 09:05)',
  ],
  [
    'a hit of the boot cache of a card with no checkpoint is no cold boot',
    { on: true, facts, loaded: { ...loaded, hit: true, token: null } },
    'Started from the boot cache (no checkpoint)',
  ],
  ['the pref off is why it boots', { on: false, facts, loaded: { ...loaded, hit: true } }, 'Cold boot: resume off'],
  [
    'a load that is no coupled pair cannot resume',
    { on: true, facts, loaded: undefined },
    'Cold boot: not supported on this device',
  ],
  [
    'a workspace never checkpointed has none',
    { on: true, facts: { resume: null, checkpoint: null }, loaded: { ...loaded, token: null } },
    'Cold boot: no checkpoint',
  ],
  [
    'a card saved past its checkpoint is another card',
    { on: true, facts: { resume: saved, checkpoint: 'c2' }, loaded: { ...loaded, token: null } },
    'Cold boot: card changed',
  ],
  [
    'another MAIN than the checkpoint was made on',
    { on: true, facts, loaded: { ...loaded, main: 'n'.repeat(64) } },
    'Cold boot: firmware changed',
  ],
  [
    'another SHARC core than the checkpoint was made on',
    { on: true, facts, loaded: { ...loaded, core: 'core-b' } },
    'Cold boot: core changed',
  ],
  [
    'a card that names its checkpoint and still misses has moved on',
    { on: true, facts, loaded },
    'Cold boot: card changed',
  ],
] as const)('%s', (_name, input, line) => {
  expect(resumeLine(resumeOutcome(input))).toBe(line);
});

test('the saved running state counts only while the card is the overlay it was saved with', () => {
  const document = { checkpoint: 'c1', resume: saved } as unknown as WorkspaceDocument;
  expect(resumable(document)).toBe(saved);
  expect(resumable({ ...document, checkpoint: 'c2' })).toBeUndefined();
  expect(resumable({ ...document, resume: undefined })).toBeUndefined();
  expect(resumeFacts({ ...document, resume: undefined })).toEqual({ resume: null, checkpoint: 'c1' });
});
