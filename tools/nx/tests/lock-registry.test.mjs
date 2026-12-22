import { describe, expect, it } from 'vitest';
import { registryMoved } from '../lock-registry.mjs';

const pkg = (name, { version = '0.1.0', source, checksum, deps } = {}) =>
  [
    '[[package]]',
    `name = "${name}"`,
    `version = "${version}"`,
    ...(source ? [`source = "${source}"`] : []),
    ...(checksum ? [`checksum = "${checksum}"`] : []),
    ...(deps ? [`dependencies = [${deps.map((d) => `"${d}"`).join(', ')}]`] : []),
    '',
  ].join('\n');
const lock = (...pkgs) => `version = 4\n\n${pkgs.join('\n')}`;
const reg = 'registry+https://github.com/rust-lang/crates.io-index';
const serde = (o = {}) => pkg('serde', { version: '1.0.0', source: reg, checksum: 'aa', ...o });

describe('registryMoved', () => {
  it('is false when a path crate is added', () => {
    expect(registryMoved(lock(serde()), lock(serde(), pkg('dkchain')))).toBe(false);
  });
  it('is false when a path crate is renamed and its dependencies change', () => {
    const before = lock(serde(), pkg('dkrt-fixture-local-count', { deps: ['serde'] }));
    const after = lock(serde(), pkg('dkrt-svc-local-count', { deps: ['serde', 'dkchain'] }), pkg('dkchain'));
    expect(registryMoved(before, after)).toBe(false);
  });
  it('is true when a path crate gains an edge to a registry package', () => {
    expect(registryMoved(lock(serde(), pkg('app')), lock(serde(), pkg('app', { deps: ['serde 1.0.0'] })))).toBe(true);
  });
  it('is true when a path crate loses an edge to a registry package', () => {
    expect(
      registryMoved(lock(serde(), pkg('app', { deps: [`serde 1.0.0 (${reg})`] })), lock(serde(), pkg('app'))),
    ).toBe(true);
  });
  it('is false when a path crate gains an edge to a path crate', () => {
    expect(
      registryMoved(lock(serde(), pkg('app'), pkg('lib')), lock(serde(), pkg('app', { deps: ['lib'] }), pkg('lib'))),
    ).toBe(false);
  });
  it('is true when a registry version changes', () => {
    expect(registryMoved(lock(serde()), lock(serde({ version: '1.0.1' })))).toBe(true);
  });
  it('is true when a registry checksum changes', () => {
    expect(registryMoved(lock(serde()), lock(serde({ checksum: 'bb' })))).toBe(true);
  });
  it('is true when a registry package is added', () => {
    expect(registryMoved(lock(serde()), lock(serde(), pkg('rand', { source: reg, checksum: 'cc' })))).toBe(true);
  });
  it('is true when a registry package is removed', () => {
    expect(registryMoved(lock(serde(), pkg('rand', { source: reg, checksum: 'cc' })), lock(serde()))).toBe(true);
  });
  it('is true for text that does not parse', () => {
    expect(registryMoved(lock(serde()), 'not = [toml')).toBe(true);
  });
  it('is true for an added file with registry packages', () => {
    expect(registryMoved(null, lock(serde()))).toBe(true);
  });
});
