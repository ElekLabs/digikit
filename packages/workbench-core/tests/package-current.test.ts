// When Transfer offers the system package (packages/workbench-core/src/runtime/system-package.ts, `packageNotCurrent`).
import { fileHashHex, type DkInfoFull, type DkSession } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { packageNotCurrent, SYSTEM_PACKAGE_PATH } from '../src/runtime/system-package.ts';

const pkg = { runtime: 0x205, bytes: Uint8Array.of(1, 2, 3) };
const info = { runtime: 0x205, caps: 0 } as DkInfoFull;
const card = (bytes: Uint8Array | undefined) =>
  ({
    list: async () => (bytes ? [{ path: SYSTEM_PACKAGE_PATH, size: bytes.length, hash: fileHashHex(bytes) }] : []),
  }) as unknown as Pick<DkSession, 'list'>;

test('an old or missing package on a runtime the package is for is offered, whatever runs', async () => {
  expect(await packageNotCurrent(card(pkg.bytes), info, pkg)).toBe(false);
  expect(await packageNotCurrent(card(Uint8Array.of(9, 9, 9)), info, pkg)).toBe(true);
  expect(await packageNotCurrent(card(undefined), info, pkg)).toBe(true);
});

test('a runtime of another version needs a flash first: nothing is offered', async () => {
  expect(await packageNotCurrent(card(Uint8Array.of(9)), { ...info, runtime: 0x204 }, pkg)).toBe(false);
});
