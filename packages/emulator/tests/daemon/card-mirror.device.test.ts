import fs from 'node:fs';
import path from 'node:path';
import { expect } from 'vitest';
import { fileHashHex } from '@digi/dk-session';
import type { PatchedSession } from '@digi/test-support/device/test-runtime';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware: "the guest's own card writes (a protocol upload and delete) are what the mirror folder follows",
  dsp: 'zero',
  plusdrive: true,
});

/**
 * Controller contract, the card and its mirror: a file the guest writes to the module store reaches the session's mirror folder
 * (`digikit/<path>`) when the quiet period without another card write has run out; `card.folder` then lists it with its size and hash
 * and says the folder is mirrored continuously; `card.sync` mirrors at once and removes what the card no longer has. Firmware only: the
 * guest's own card writes (a protocol upload and delete) are what the mirror follows. The quiet period's arithmetic is the controller's unit tests
 * (`cardmirror.rs`); the card the load builds and boots is every device test's start.
 */
interface Folder {
  folder: string;
  continuous: boolean;
  behind: boolean;
  files: { path: string; bytes: number; hash: string }[];
}

const PATH = 'cfg/contract-mirror.bin';

async function expectMirror({ session, dk }: PatchedSession): Promise<void> {
  const mirrored = path.join(session.runDir, 'mirror', 'digikit', PATH);
  const data = Uint8Array.from({ length: 700 }, (_, i) => (i * 7 + 3) & 0xff);
  const hash = fileHashHex(data);
  await expectRuntimeReady(session);

  await dk.put(PATH, data);
  // the store follows the guest's card writes after the quiet period
  await expectPollEmulated(
    session,
    async () => (fs.existsSync(mirrored) ? fileHashHex(fs.readFileSync(mirrored)) : null),
    (value) => expect(value).toBe(hash),
    { emulatedMs: 30_000, intervalMs: 500, message: `mirror: ${mirrored}` },
  );
  const folder = await session.client.call<Folder>('card.folder');
  expect(folder.folder, 'the session owns the mirror folder').toBe(path.join(session.runDir, 'mirror'));
  expect(folder.continuous).toBe(true);
  expect(
    folder.files.find((f) => f.path === PATH),
    'the file is listed with its size and hash',
  ).toMatchObject({
    bytes: data.length,
    hash,
  });

  await dk.delete(PATH);
  const synced = await session.client.call<Folder>('card.sync');
  expect(fs.existsSync(mirrored), 'card.sync removes the deleted file at once').toBe(false);
  expect(synced.files.some((f) => f.path === PATH)).toBe(false);
  expect(synced.behind, 'a synced folder is not behind the card').toBe(false);
}

runtimeTests('the card mirror follows the guest and card.sync is immediate', expectMirror, {
  dsp: 'zero',
  mirror: true,
});
