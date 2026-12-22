import { describe, expect, it } from 'vitest';
import { manifestMoved, registryMoved } from '../lock-registry.mjs';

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
const rand = () => pkg('rand', { source: reg, checksum: 'cc' });

describe('registryMoved', () => {
  it('is false when a path crate is added', () => {
    expect(registryMoved(lock(serde()), lock(serde(), pkg('dkchain')))).toBe(false);
  });
  it('is false when a path crate is renamed and its dependencies change', () => {
    const before = lock(serde(), pkg('dkrt-fixture-local-count', { deps: ['serde'] }));
    const after = lock(serde(), pkg('dkrt-svc-local-count', { deps: ['serde', 'dkchain'] }), pkg('dkchain'));
    expect(registryMoved(before, after)).toBe(false);
  });
  it('is false when a registry name is new', () => {
    expect(registryMoved(lock(serde()), lock(serde(), rand()))).toBe(false);
  });
  it('is false when a registry name is removed', () => {
    expect(registryMoved(lock(serde(), rand()), lock(serde()))).toBe(false);
  });
  it('is false when a path crate gains an edge to a registry package', () => {
    expect(registryMoved(lock(serde(), pkg('app')), lock(serde(), pkg('app', { deps: ['serde 1.0.0'] })))).toBe(false);
  });
  it('is true when a registry version is bumped', () => {
    expect(registryMoved(lock(serde()), lock(serde({ version: '1.0.1' })))).toBe(true);
  });
  it('is true when a registry checksum changes', () => {
    expect(registryMoved(lock(serde()), lock(serde({ checksum: 'bb' })))).toBe(true);
  });
  it('is true when a registry source changes', () => {
    expect(registryMoved(lock(serde()), lock(serde({ source: 'git+https://example.com/serde' })))).toBe(true);
  });
  it('is true for text that does not parse', () => {
    expect(registryMoved(lock(serde()), 'not = [toml')).toBe(true);
  });
  it('is true for an added file with registry packages', () => {
    expect(registryMoved(null, lock(serde()))).toBe(true);
  });
});

describe('manifestMoved', () => {
  const base = [
    '[package]',
    'name = "app"',
    '',
    '[dependencies]',
    'serde = { version = "1", features = ["derive"] }',
    '',
  ].join('\n');
  it('is false when a dependency is added', () => {
    expect(manifestMoved(base, `${base}rand = "0.8"\n`)).toBe(false);
  });
  it('is false when a build-dependency is added', () => {
    expect(manifestMoved(base, `${base}\n[build-dependencies]\ncc = "1"\n`)).toBe(false);
  });
  it('is false when a dependency is removed', () => {
    expect(manifestMoved(`${base}rand = "0.8"\n`, base)).toBe(false);
  });
  it('is false when a dev-dependency changes', () => {
    expect(manifestMoved(`${base}\n[dev-dependencies]\nfoo = "1"\n`, `${base}\n[dev-dependencies]\nfoo = "2"\n`)).toBe(
      false,
    );
  });
  it('is true when the features of an existing dependency change', () => {
    expect(manifestMoved(base, base.replace('"derive"', '"derive", "rc"'))).toBe(true);
  });
  it('is true when the profile changes', () => {
    expect(manifestMoved(base, `${base}\n[profile.release]\nopt-level = 3\n`)).toBe(true);
  });
  it('is true for text that does not parse', () => {
    expect(manifestMoved(base, 'not = [toml')).toBe(true);
  });
});
