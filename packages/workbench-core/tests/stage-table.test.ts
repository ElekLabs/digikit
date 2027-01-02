import { expect, test } from 'vitest';
import { stageInputOf, stageView } from '../src/profile/stage-table.ts';

const hash = 'ab'.repeat(32);
const devices = [{ id: 'dx', stem: 'dx-file', firmware: [{ version: '1.0', sha256: hash }] }];
const files = {
  chain: async (stem: string) => (stem === 'dx-file' ? 'chain text' : undefined),
  stage: async (port: string) => (port === 'dx-1.0' ? 'port text' : undefined),
};

test('the stage input is the text of both files, not a parse of them', async () => {
  expect(await stageInputOf({ target: 'dx', sha256: hash }, devices, files)).toEqual({
    device: 'dx-1.0',
    chain: 'chain text',
    port: 'port text',
  });
});

test('what cannot be had is a reason in the input, never an absent input', async () => {
  const unknownDevice = await stageInputOf({ target: 'other', sha256: hash }, devices, files);
  expect(unknownDevice.unavailable).toContain('no device other');
  const unknownFirmware = await stageInputOf({ target: 'dx', sha256: 'cd'.repeat(32) }, devices, files);
  expect(unknownFirmware.unavailable).toContain('no dx firmware');
  const failing = { ...files, chain: async () => Promise.reject(new Error('disk gone')) };
  const failed = await stageInputOf({ target: 'dx', sha256: hash }, devices, failing);
  expect(failed.unavailable).toContain('disk gone');
});

test('the reason of the report reaches the view in place of the table', () => {
  const count = { self_count: 1, share: 100 };
  const stages = { rows: [], unassigned: count, total: count };
  expect(stageView({ stagesUnavailable: 'no chain file for dx-1.0', stages })).toEqual({
    unavailable: 'no chain file for dx-1.0',
  });
  expect(stageView({})).toBeUndefined();
  expect(stageView({ calibrationNote: 'no stage table was given' })).toEqual({
    unavailable: 'calibration not applied: no stage table was given',
  });
  const shown = stageView({ stages, calibrationNote: 'no blocks' });
  expect(shown && 'rows' in shown && shown.calibrationNote).toBe('no blocks');
});

test('a row names the nodes that share its sum, or why it is in none', () => {
  const count = { self_count: 1, share: 50 };
  const rows = [
    { stage: 'sends', part: 'driver', nodes: ['send.chorus', 'send.delay'], ...count },
    { stage: 'shared', part: 'maths', outside: 'helpers', ...count },
  ];
  const shown = stageView({ stages: { rows, unassigned: count, total: count } });
  expect(shown && 'rows' in shown && shown.rows.map((r) => r.detail)).toEqual([
    '50.0 % · send.chorus, send.delay',
    '50.0 % · helpers',
    '50.0 %',
    '50.0 %',
  ]);
});
