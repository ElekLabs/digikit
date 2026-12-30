// The bump decision: what a change to a service's surface needs, below 1.0 and from 1.0.
import { describe, expect, it } from 'vitest';
import { abiSignature } from '../service-surface.mjs';
import { raiseSince, releasedBaseline, sinceFailures, verdict } from '../service-versions.mjs';

const imp = (name, sig = 'i32 ()') => ({ name, sig });
const rec = (name, kind = 1, len = 16) => ({ name, kind, len });
const surface = (imports, records = []) => ({ service: 'machines', imports, records });
const baseline = (version, imports, records) => ({ ...surface(imports, records), version });
const base = [imp('dk_a'), imp('dk_b')];
const status = (b, c, version) => verdict(b, c, version).status;

describe('service versions', () => {
  const at = baseline('0.8.2', base, [rec('param')]);
  it('passes an unchanged surface at any version from the baseline on', () => {
    expect(status(at, surface(base, [rec('param')]), '0.8.2')).toBe('ok');
    expect(status(at, surface(base, [rec('param')]), '0.9.0')).toBe('ok');
  });
  it('fails a version below the baseline', () => {
    expect(status(at, surface(base, [rec('param')]), '0.8.1')).toBe('fail');
  });
  it('needs a patch for an addition, and calls the baseline stale once it has it', () => {
    const added = surface([...base, imp('dk_c')], [rec('param')]);
    expect(status(at, added, '0.8.2')).toBe('fail');
    expect(status(at, added, '0.8.3')).toBe('stale');
  });
  it('needs a minor for a changed signature', () => {
    const changed = surface([imp('dk_a', 'void ()'), imp('dk_b')], [rec('param')]);
    expect(status(at, changed, '0.8.9')).toBe('fail');
    expect(status(at, changed, '0.9.0')).toBe('stale');
  });
  it('needs a minor for a removed import or record, and for a changed record length', () => {
    expect(status(at, surface([imp('dk_a')], [rec('param')]), '0.8.3')).toBe('fail');
    expect(status(at, surface(base, []), '0.8.3')).toBe('fail');
    expect(status(at, surface(base, [rec('param', 1, 20)]), '0.8.3')).toBe('fail');
    expect(status(at, surface(base, [rec('param', 1, 20)]), '0.9.0')).toBe('stale');
  });
  it('needs a major for a break from 1.0', () => {
    const one = baseline('1.2.0', base, []);
    const removed = surface([imp('dk_a')]);
    expect(status(one, removed, '1.3.0')).toBe('fail');
    expect(status(one, removed, '2.0.0')).toBe('stale');
    expect(status(one, surface([...base, imp('dk_c')]), '1.3.0')).toBe('stale');
  });
});

describe('abiSignature', () => {
  it('drops parameter names and keeps the types', () => {
    expect(abiSignature('void (dk_param *prm, u32 glyph)')).toBe('void (dk_param *, u32)');
    expect(abiSignature('dk_machine *(dk_module_ctx *ctx, u32 index, const char *name, const char *short_name)')).toBe(
      'dk_machine *(dk_module_ctx *, u32, const char *, const char *)',
    );
    expect(abiSignature('i32 (dk_module_ctx *ctx, dk_sample_pool **out)')).toBe(
      'i32 (dk_module_ctx *, dk_sample_pool **)',
    );
    expect(abiSignature('u32 ()')).toBe('u32 ()');
  });
  it('gives the same signature for a renamed parameter and another for a changed type', () => {
    expect(abiSignature('void (dk_param *prm, u32 glyph)')).toBe(abiSignature('void (dk_param *p, u32 g)'));
    expect(abiSignature('void (dk_param *prm, u32 glyph)')).not.toBe(abiSignature('void (dk_param *prm, i32 glyph)'));
  });
});

describe('the since of a provided import', () => {
  const at = (name, since) => ({ name, since });
  it('is on the service MINOR in 0.x, and may be a later patch of it', () => {
    expect(sinceFailures([at('a', '0.9.0'), at('b', '0.9.2')], '0.9.3')).toEqual([]);
    expect(sinceFailures([at('a', '0.8.2')], '0.9.0')).toHaveLength(1);
    expect(sinceFailures([at('a', '0.9.4')], '0.9.3')).toHaveLength(1);
  });
  it('is on the service MAJOR from 1.0', () => {
    expect(sinceFailures([at('a', '1.0.0'), at('b', '1.3.0')], '1.4.0')).toEqual([]);
    expect(sinceFailures([at('a', '1.9.0')], '2.0.0')).toHaveLength(1);
  });
  it('is raised by a bump for that service only, and a patch of the new MINOR stays', () => {
    const sdk = [
      '[[import]]',
      'name = "a"',
      'service = "machines"',
      'since = "0.8.2" # x',
      '[[import]]',
      'name = "b"',
      'service = "machines"',
      'since = "0.9.1"',
      '[[import]]',
      'name = "c"',
      'service = "fx"',
      'since = "0.8.2"',
      '[[import]]',
      'name = "d"',
      'since = "0.7.0"',
    ].join('\n');
    expect(
      raiseSince(sdk, 'machines', '0.9.1')
        .split('\n')
        .filter((l) => l.startsWith('since')),
    ).toEqual(['since = "0.9.0" # x', 'since = "0.9.1"', 'since = "0.8.2"', 'since = "0.7.0"']);
  });
});

describe('a service without surface.toml', () => {
  const manifest = 'services/midi/dks/module.toml';
  const text =
    '[module]\nid = "core/services/midi"\nversion = "0.1.0"\n[[service.record]]\nname = "midi_item"\nkind = 1\nlen = 12\n';
  const atMain = (files) => (path) => files[path];
  const changed = surface([], [rec('midi_item', 1, 16)]);

  it('is new, with nothing to break, when main does not know it', () => {
    const released = releasedBaseline(atMain({}), manifest);
    expect(released).toBeUndefined();
    expect(verdict(released, changed, '0.1.0').status).toBe('new');
  });

  it('is compared with what main has once it is there', () => {
    const released = releasedBaseline(atMain({ [manifest]: text }), manifest);
    expect(verdict(released, surface([], [rec('midi_item', 1, 12)]), '0.1.0').status).toBe('ok');
    expect(verdict(released, changed, '0.1.0').status).toBe('fail');
    expect(verdict(released, changed, '0.2.0').status).toBe('stale');
  });
});
