import { expect, test } from 'vitest';
import { blobSound } from '../../src/dsp-page/blob-sound';

test('plays an embedded sound from a blob address and releases it', async () => {
  const made: Blob[] = [];
  const revoked: string[] = [];
  const sound = blobSound({
    createObjectURL: (blob) => `blob:${made.push(blob as Blob)}`,
    revokeObjectURL: (url) => revoked.push(url),
  })(`data:audio/wav;base64,${btoa('RIFF\0\xff')}`);
  expect(sound.url).toBe('blob:1');
  expect(made[0]!.type).toBe('audio/wav');
  expect([...new Uint8Array(await made[0]!.arrayBuffer())]).toEqual([82, 73, 70, 70, 0, 255]);
  sound.release();
  expect(revoked).toEqual(['blob:1']);
});
