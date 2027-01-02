import { expect, test } from 'vitest';
import { stageFiles } from '../../src/profile/stage-files';

test('the app carries the chain file of a device, and none for a device without one', async () => {
  expect(await stageFiles.chain('digitakt-ii')).toContain('[[chain.stage]]');
  expect(await stageFiles.chain('no-such-device')).toBeUndefined();
});
