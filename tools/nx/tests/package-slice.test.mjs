import { describe, expect, it } from 'vitest';
import { packageSlice } from '../package-slice.mjs';

const manifest = (extra = {}) =>
  JSON.stringify({
    name: 'x',
    packageManager: 'pnpm@1',
    devDependencies: { oxlint: '1.0.0', vitest: '1.0.0' },
    ...extra,
  });

describe('the slice of a package.json', () => {
  it('ignores the dependency tables and the version', () => {
    const bumped = manifest({ devDependencies: { oxlint: '1.0.0', vitest: '2.0.0' }, version: '3.0.0' });
    expect(packageSlice(bumped)).toBe(packageSlice(manifest()));
  });

  it('moves with the package manager, the scripts and the overrides', () => {
    expect(packageSlice(manifest({ packageManager: 'pnpm@2' }))).not.toBe(packageSlice(manifest()));
    expect(packageSlice(manifest({ scripts: { lint: 'oxlint' } }))).not.toBe(packageSlice(manifest()));
    expect(packageSlice(manifest({ pnpm: { overrides: { a: '1' } } }))).not.toBe(packageSlice(manifest()));
  });

  it('hashes the whole text when it is not JSON', () => {
    expect(packageSlice('{').startsWith('whole:')).toBe(true);
  });
});
