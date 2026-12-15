import assert from 'node:assert/strict';
import { afterEach, test, vi } from 'vitest';
import { startCoverage } from '../src/emulator/coverage-ranges.ts';

afterEach(() => vi.unstubAllEnvs());

test('with DIGI_COVERAGE=1 a client without the coverage calls is never asked', async () => {
  vi.stubEnv('DIGI_COVERAGE', '1');
  await startCoverage({}, 'dn2', '1.12');
});

test('with DIGI_COVERAGE=1 a daemon client starts the recording; unset, it is not asked', async () => {
  const calls: unknown[] = [];
  const client = { coverageStart: async (ranges: unknown) => void calls.push(ranges) };
  vi.stubEnv('DIGI_COVERAGE', '1');
  await startCoverage(client, 'dn2', '1.12');
  assert.equal(calls.length, 1);
  vi.stubEnv('DIGI_COVERAGE', '');
  await startCoverage(client, 'dn2', '1.12');
  assert.equal(calls.length, 1);
});
