import { describe, expect, it } from 'vitest';
import { ProfileResolver, decide, failedDecision, launchDecision } from '../pgo/profile-resolver.mjs';

const facts = (over = {}) => ({
  optOut: false,
  host: true,
  pgo: true,
  rustflags: false,
  explicitCore: false,
  core: '',
  found: () => ({ status: 'ok', detail: '/s/p1.profdata', profile: '/s/p1.profdata' }),
  ...over,
});

describe('decide: the one policy for a build', () => {
  it('uses a key match silently', () => {
    const d = decide('dn2', facts());
    expect(d).toMatchObject({ state: 'ok', profile: '/s/p1.profdata', warning: '', error: '' });
  });

  it('uses the newest profile of a drifted key with one warning that names the change and the retrain command', () => {
    const d = decide(
      'dt2',
      facts({ found: () => ({ status: 'stale', detail: 'changed: sources', profile: '/s/old.profdata' }) }),
    );
    expect(d.state).toBe('stale');
    expect(d.profile).toBe('/s/old.profdata');
    expect(d.warning).toContain('changed: sources');
    expect(d.warning).toContain('mise run perf:pgo');
    expect(d.error).toBe('');
  });

  it('refuses a device with PGO and no profile, naming the retrain command and the opt-out', () => {
    const d = decide('both', facts({ found: () => ({ status: 'missing', detail: 'no manifest' }) }));
    expect(d.state).toBe('missing');
    expect(d.error).toContain('mise run perf:pgo');
    expect(d.error).toContain('DIGI_EMU_PGO=0');
  });

  it('builds plain, without an error, with the opt-out, on a host without PGO and for a target without a profile', () => {
    for (const over of [{ optOut: true }, { host: false }, { pgo: false }]) {
      const d = decide('dn2', facts({ ...over, found: () => assertNotCalled() }));
      expect(d).toMatchObject({ state: 'off', profile: '', warning: '', error: '' });
    }
  });

  it('skips PGO with a warning when RUSTFLAGS is set, and names a missing core as its own error', () => {
    expect(decide('dn2', facts({ rustflags: true })).state).toBe('skipped');
    const d = decide('dt2', facts({ core: 'no generated DT2 core registered' }));
    expect(d).toMatchObject({ state: 'no-core', error: 'no generated DT2 core registered' });
  });

  it('asks neither about RUSTFLAGS nor about the core when the caller names the core', () => {
    expect(decide('dn2', facts({ explicitCore: true, rustflags: true, core: 'unknown' })).state).toBe('ok');
  });
});

const assertNotCalled = () => {
  throw new Error('the profile of this tree was asked for a build that goes plain');
};

describe('ProfileResolver.check', () => {
  const record = (components, extra = {}) => ({ components, profdata: { path: '/s/p.profdata' }, ...extra });
  const make = ({ newest, exact, components, installed = true, files = ['/s/p.profdata'], records = true, compute }) =>
    new ProfileResolver({
      store: {
        hasRecords: () => records,
        findNewest: () => newest,
        findByKey: () => exact,
        profilePath: (_d, r) => r.profdata.path,
      },
      keys: { compute: compute ?? (() => ({ components, key: 'k' })), desktopDigest: () => 'desk', has: () => true },
      cores: {},
      toolchain: { installed: () => installed, name: 'T' },
      files: { isFile: (p) => files.includes(p) },
      env: {},
    });

  it('is ok when a record of this key exists, whatever the newest record holds', () => {
    const r = make({ newest: record({ a: '1' }), exact: record({ a: '2' }), components: { a: '2' } });
    expect(r.check('dn2').status).toBe('ok');
  });

  it('is stale and names the components that differ when no record has this key', () => {
    const r = make({ newest: record({ a: '1', b: '1' }), components: { a: '2', b: '1', c: '3' } });
    expect(r.check('dn2')).toMatchObject({ status: 'stale', detail: 'changed: a, c' });
  });

  it('is ok on the newest record when no component differs from it', () => {
    const r = make({ newest: record({ a: '1' }), components: { a: '1' } });
    expect(r.check('dn2').status).toBe('ok');
  });

  it('is missing without a record or when its profile file is gone', () => {
    expect(make({ newest: undefined }).check('dn2').status).toBe('missing');
    expect(make({ newest: record({}), files: [] }).check('dn2').status).toBe('missing');
  });

  it('uses a record of this key trained on a branch, though the main-only fallback has no record', () => {
    const r = make({ newest: undefined, exact: record({ a: '2' }, { on_main: false }), components: { a: '2' } });
    expect(r.check('dn2').status).toBe('ok');
  });

  it('is missing at once, without computing the key, when the store has no record at all', () => {
    const r = make({
      records: false,
      compute: () => {
        throw new Error('cargo was run');
      },
    });
    expect(r.check('dn2')).toMatchObject({ status: 'missing' });
  });

  it('is stale, not missing, when the toolchain is not installed', () => {
    expect(make({ newest: record({}), installed: false }).check('dn2').status).toBe('stale');
  });
});

describe('launchDecision: the workbench dev launch never blocks', () => {
  const mine = (over) => decide('both', facts(over));

  it('turns a missing profile into one warning naming the fix, and a plain build', () => {
    const d = launchDecision(mine({ found: () => ({ status: 'missing', detail: 'no manifest' }) }));
    expect(d).toMatchObject({ state: 'off', profile: '', error: '' });
    expect(d.warning).toContain('mise run perf:pgo');
    expect(d.warning.split('\n')).toHaveLength(1);
  });

  it('turns a missing generated core and a key that cannot be computed into a warning too', () => {
    const noCore = launchDecision(mine({ core: 'no generated DT2 core registered (set SHARC_GEN_DIR_DT2)' }));
    expect(noCore).toMatchObject({ state: 'off', error: '' });
    expect(noCore.warning).toContain('SHARC_GEN_DIR_DT2');
    const failed = launchDecision({
      device: 'both',
      flags: '',
      ...failedDecision('both', new Error('Cargo.lock needs cargo update -w')),
    });
    expect(failed).toMatchObject({ state: 'off', error: '' });
    expect(failed.warning).toContain('cargo update -w');
  });

  it('keeps a usable profile, a stale one with its warning, and the opt-outs', () => {
    expect(launchDecision(mine())).toMatchObject({ state: 'ok', profile: '/s/p1.profdata', warning: '' });
    const stale = launchDecision(
      mine({ found: () => ({ status: 'stale', detail: 'changed: sources', profile: '/s/o.profdata' }) }),
    );
    expect(stale).toMatchObject({ state: 'stale', profile: '/s/o.profdata' });
    expect(stale.warning).toContain('stale');
    expect(launchDecision(mine({ optOut: true }))).toMatchObject({ state: 'off', warning: '', error: '' });
  });
});
