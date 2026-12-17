// The feature-gated test check: which cfg gates count as test code, which commands enable which features, and what a miss reports.
import { describe, expect, it } from 'vitest';
import { closure, featuresOfCommand, gatesOf, judge, requiredFeatureGates } from '../feature-gated-tests.mjs';

const features = (rel, text) => gatesOf(rel, text).map((g) => g.feature);

describe('feature-gated test code', () => {
  it('finds a test module and a test fn behind a feature', () => {
    expect(features('src/lib.rs', '#[cfg(all(test, feature = "sharc"))]\nmod tests;\n')).toEqual(['sharc']);
    expect(features('src/a.rs', '#[cfg(feature = "x")]\n#[test]\nfn t() {}\n')).toEqual(['x']);
    expect(features('src/a.rs', '#[cfg(feature = "x")]\nmod tests {\n}\n')).toEqual(['x']);
  });

  it('counts every feature gate in a tests file and an inner file attribute', () => {
    expect(features('tests/late.rs', '#![cfg(feature = "trace")]\n')).toEqual(['trace']);
    expect(features('src/audio_out/tests.rs', 'fn helper() {}\n#[cfg(feature = "play")]\nfn h() {}\n')).toEqual([
      'play',
    ]);
  });

  it('skips gates on product code, any(test, ...) and negations', () => {
    expect(features('src/a.rs', '#[cfg(feature = "x")]\nfn product() {}\n')).toEqual([]);
    expect(features('src/a.rs', '#[cfg(any(test, feature = "fake"))]\nmod fake;\n')).toEqual([]);
    expect(features('src/a.rs', '#[cfg(not(feature = "x"))]\n#[test]\nfn t() {}\n')).toEqual([]);
  });

  it('reads required-features of a [[test]] entry', () => {
    expect(
      requiredFeatureGates({ test: [{ name: 'e2e', 'required-features': ['a', 'b'] }] }).map((g) => g.feature),
    ).toEqual(['a', 'b']);
    expect(requiredFeatureGates({})).toEqual([]);
  });
});

describe('features a test command enables', () => {
  const table = {
    default: ['server'],
    server: [],
    sharc: ['digi-coupled/sharc'],
    profile: ['sharc', 'play'],
    play: [],
  };

  it('adds default and what a named feature forwards to inside the crate', () => {
    expect([...closure(['profile'], table)].toSorted()).toEqual(['play', 'profile', 'sharc']);
    expect([...featuresOfCommand('cargo nextest run -p c --features profile', 'c', table)].toSorted()).toEqual([
      'default',
      'play',
      'profile',
      'server',
      'sharc',
    ]);
  });

  it('honours --no-default-features and --all-features, and ignores another crate or a non-test command', () => {
    expect([...featuresOfCommand('cargo nextest run -p c --no-default-features --features play', 'c', table)]).toEqual([
      'play',
    ]);
    expect(featuresOfCommand('cargo test -p c --all-features', 'c', table).has('sharc')).toBe(true);
    expect(featuresOfCommand('cargo nextest run -p other', 'c', table)).toBeNull();
    expect(featuresOfCommand('cargo build -p c --features sharc', 'c', table)).toBeNull();
  });
});

describe('judge', () => {
  const gate = { crate: 'c', feature: 'sharc', where: 'src/lib.rs:712' };

  it('fails a gate no target enables, with the fix', () => {
    const r = judge([gate, gate], new Map([['c', new Set(['default'])]]));
    expect(r.fail).toBe(true);
    expect(r.out).toHaveLength(1);
    expect(r.out[0]).toMatch(
      /^src\/lib\.rs:712: .*"sharc" of c.*TEST_FEATURES in tools\/nx\/cargo\.mjs \(\{ 'c': 'sharc' \}\)/,
    );
  });

  it('passes a covered gate', () => {
    expect(judge([gate], new Map([['c', new Set(['sharc'])]])).fail).toBe(false);
  });
});
