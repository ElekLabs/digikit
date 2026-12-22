import { describe, expect, it } from 'vitest';
import { manifestSettingsMoved, registryMoved } from '../lock-registry.mjs';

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

describe('manifestSettingsMoved', () => {
  const base = '[package]\nname = "a"\nedition = "2021"\n[features]\ndefault = []\n[dependencies]\nserde = "1"\n';
  it('is false for a new dependency entry', () => {
    expect(manifestSettingsMoved(base, `${base}rand = "0.8"\n[build-dependencies]\ncc = "1"\n`)).toBe(false);
  });
  it('is true for a profile change', () => {
    expect(manifestSettingsMoved(base, `${base}[profile.release]\nopt-level = "z"\n`)).toBe(true);
  });
  it('is true for lints', () => {
    expect(manifestSettingsMoved(base, `${base}[lints.rust]\nunsafe_code = "forbid"\n`)).toBe(true);
  });
  it('is true for the edition', () => {
    expect(manifestSettingsMoved(base, base.replace('2021', '2024'))).toBe(true);
  });
  it('is true for a features table change', () => {
    expect(manifestSettingsMoved(base, base.replace('default = []', 'default = ["x"]\nx = []'))).toBe(true);
  });
  it('is true for unparseable text', () => {
    expect(manifestSettingsMoved(base, 'not = [toml')).toBe(true);
  });
  it('is false for a new file', () => {
    expect(manifestSettingsMoved(null, base)).toBe(false);
  });
});
