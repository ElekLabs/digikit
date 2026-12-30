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

test("an envelope with the package's flash facts gives them beside the package", async () => {
  const facts = '{"table":[5,13],"revision":{}}';
  const text = (s: string) => [...new TextEncoder().encode(s)];
  const sealed = envelope(0, 31, 2, 7, ...text('DKFL'), 0, 0, 0, facts.length, ...text(facts), 0x44, 0x4b);
  const pkg = await readSystemPackage(async () => sealed, plan);
  expect(pkg.facts).toBe(facts);
  expect([...pkg.bytes]).toEqual([0x44, 0x4b]);
});
