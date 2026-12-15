import { expect, test } from 'vitest';
import { readSystemPackage } from '../src/runtime/system-package-source.ts';

const plan = async () => [] as const;
const envelope = (...bytes: number[]) => new Uint8Array(bytes).buffer;

test('the runtime version is the big-endian prefix and the rest is the package', async () => {
  const pkg = await readSystemPackage(async () => envelope(0, 31, 2, 7, 0x44, 0x4b), plan);
  expect(pkg.runtime).toBe(0x001f0207);
  expect([...pkg.bytes]).toEqual([0x44, 0x4b]);
  expect(pkg.plan).toBe(plan);
});

test('a missing or truncated envelope is refused', async () => {
  for (const bytes of [undefined, envelope(), envelope(0, 31, 2, 7)])
    await expect(readSystemPackage(async () => bytes, plan)).rejects.toThrow(/missing or truncated/);
});
