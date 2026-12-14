import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { expect, test } from 'vitest';
import { withMachineFields } from '../../src/workspace/workspace-machine';
import { withoutImagePin } from '../../src/workspace/workspace-edits';

// The field list and the two predicates are pinned by the shared fixture (`workspace-document.test.ts`).
const sha = (c: string) => c.repeat(64);
const emulator = {
  firmware: { path: '/f.syx', sha256: sha('a'), runtime: true, dsp: true, imageSha256: sha('b') as string | null },
  restoreCheckpoint: true,
  card: { origin: 'built' as const, checkpoint: null as string | null },
};
const both: WorkspaceDocument = {
  schema: 'dk.workspace/3',
  id: 'w',
  name: 'W',
  device: 'model-a',
  target: 'emulator',
  emulator,
  hardware: { port: 'A' },
};
const { emulator: _none, ...rest } = both;
const bench: WorkspaceDocument = { ...rest, target: 'hardware' };

test('the machine fields a persist wrote are copied verbatim, and nothing of the user is touched', () => {
  const edited: WorkspaceDocument = {
    ...both,
    name: 'Edited',
    emulator: {
      ...emulator,
      firmware: { ...emulator.firmware, runtime: false },
      resume: { overlay: sha('c'), token: 'old', main: 'm', core: 'c', savedMs: 1 },
    },
  };
  const resume = { overlay: sha('d'), token: 'new', main: 'm', core: 'c', savedMs: 2 };
  const result = withMachineFields(edited, { checkpoint: sha('d'), resume, imageSha256: sha('e') });
  expect(result.emulator).toMatchObject({
    card: { checkpoint: sha('d') },
    resume,
    firmware: { imageSha256: sha('e'), runtime: false },
  });
  expect({ ...result, emulator: undefined }).toEqual({ ...edited, emulator: undefined });
  // no running state written: the old one goes; a pin of none clears the pin
  const bare = withMachineFields(edited, { checkpoint: sha('d'), imageSha256: null });
  expect(bare.emulator?.resume).toBeUndefined();
  expect(bare.emulator?.firmware.imageSha256).toBeNull();
  // a workspace with no emulator, or an answer with no machine fields, is left as it is
  expect(withMachineFields(bench, { checkpoint: sha('d'), imageSha256: null })).toBe(bench);
  expect(withMachineFields(edited, undefined)).toBe(edited);
});

test("a machine field the page changed after the send keeps the page's value; the others take what was written", () => {
  const sent = both;
  const page = withoutImagePin(both); // the page dropped the pin while the persist ran
  const result = withMachineFields(page, { checkpoint: sha('d'), imageSha256: sha('e') }, sent);
  expect(result.emulator?.firmware.imageSha256).toBeNull();
  expect(result.emulator?.card.checkpoint).toBe(sha('d'));
});
