import { describe, expect, it } from 'vitest';
import { staleExperiments } from '../pgo/experiment-output.mjs';
import { ProfilePublisher, staleRecords, unusedProfiles } from '../pgo/profile-publisher.mjs';
import { ProfileStore } from '../pgo/profile-store.mjs';
import { Trainer } from '../pgo/trainer.mjs';
import { TrainingPreflight } from '../pgo/training-preflight.mjs';
import { TrainingOrigin } from '../pgo/training-origin.mjs';
import { isCurrentTraining } from '../pgo/training-inputs.mjs';
import { appGates, failedGate } from '../pgo/workload-runner.mjs';

const stored = {
  inputs: { runs: 1 },
  desktop_sha256: 'D',
  fixtures: { dn2: { sha256: 'a', firmware_version: '1', directory: '/x' } },
};
const now = {
  profileExists: true,
  inputs: { runs: 1 },
  desktop: 'D',
  fixtures: { dn2: { sha256: 'a', firmware_version: '1', directory: '/y' } },
};

describe('isCurrentTraining', () => {
  it('is current when the profile exists and the inputs match; where a fixture lies does not matter', () => {
    expect(isCurrentTraining(stored, now)).toBe(true);
  });

  it.each([
    ['no record', undefined, now],
    ['no profile file', stored, { ...now, profileExists: false }],
    ['changed inputs', stored, { ...now, inputs: { runs: 2 } }],
    ['a record without inputs', { ...stored, inputs: undefined }, now],
    ['changed desktop digest', stored, { ...now, desktop: 'E' }],
    ['changed fixture content', stored, { ...now, fixtures: { dn2: { sha256: 'b', firmware_version: '1' } } }],
  ])('trains again for %s', (_, record, given) => {
    expect(isCurrentTraining(record, given)).toBe(false);
  });
});

describe('appGates', () => {
  const text = 'coupled_workload_elapsed_seconds=12.5\nframes_completed: 1139\nnative_audio_link_timing_window=a b\n';

  it('reads the gates of the app run', () => {
    expect(appGates(text, 1139)).toEqual({ elapsed: 12.5, frames: 1139, line: 'native_audio_link_timing_window=a b' });
  });

  it('refuses another frame count and a missing line', () => {
    expect(() => appGates(text, 1000)).toThrow('1139 != 1000');
    expect(() => appGates('frames_completed: 1\n', 1)).toThrow('elapsed seconds');
  });

  it('names the first failed scenario gate of a coupled-run report', () => {
    expect(
      failedGate({
        scenarios: [{ name: 'a', gates: { ok: true } }, { name: 'b', gates: { ok: false } }, { name: 'c' }],
      }),
    ).toBe('b');
    expect(failedGate({ scenarios: [{ name: 'a' }] })).toBeUndefined();
  });
});

describe('store eviction', () => {
  const rec = (n, used, more = {}) => ({
    name: `k${n}.json`,
    used,
    trainedAt: used,
    onMain: false,
    profile: `p${n}`,
    exists: true,
    ...more,
  });

  it('keeps the four newest records, the pinned key and every fresh record', () => {
    const records = [rec(1, 100), rec(2, 200), rec(3, 300), rec(4, 400), rec(5, 500), rec(6, 600), rec(7, 99_000)];
    const gone = staleRecords(records, new Set(['k1']), 100_000);
    expect(gone.toSorted()).toEqual(['k2.json', 'k3.json']); // k7 is fresh, k1 is pinned, k4..k6 are the newest four with k7
  });

  it('keeps the newest main record and the record the link resolves to, however old', () => {
    const records = [rec(1, 100, { onMain: true }), rec(2, 200), rec(3, 300), rec(4, 400), rec(5, 500), rec(6, 600)];
    expect(staleRecords(records, new Set(['k6']), 100_000, 'p2').toSorted()).toEqual([]); // k1 is main, k2 is linked, k3..k6 are the newest four
    expect(staleRecords(records, new Set(), 100_000, undefined)).toEqual(['k2.json']);
  });

  it('does not let a main record without its profile file shield itself', () => {
    const records = [rec(1, 100, { onMain: true, exists: false }), rec(2, 200), rec(3, 300), rec(4, 400), rec(5, 500)];
    expect(staleRecords(records, new Set(), 100_000, undefined)).toEqual(['k1.json']);
  });

  it('removes the profiles no kept record names, but not fresh or temporary ones', () => {
    const profiles = [
      { name: 'a.profdata', used: 0 },
      { name: 'b.profdata', used: 0 },
      { name: 'c.profdata', used: 99_999 },
      { name: '.d.tmp', used: 0 },
    ];
    expect(unusedProfiles(profiles, new Set(['a.profdata']), 100_000)).toEqual(['b.profdata']);
  });
});

// A trainer over fakes: every collaborator records what it was asked.
const fakeTrainer = ({
  record,
  failRun = false,
  plan = { kind: 'coupled', items: [], fixtures: undefined, record: {}, workloadText: 'w', inputs: {} },
} = {}) => {
  const calls = [];
  const trainer = new Trainer({
    inputs: {
      preflight: { check: (device) => (calls.push(['plan', device]), { cores: { gen: '/g1', gen2: '/g2' }, plan }) },
      keys: {
        compute: () => ({ key: 'K'.repeat(20), components: {}, packages: [], files: 3 }),
        desktopDigest: () => 'D',
        features: () => 'f',
      },
      digests: { digest: () => ({ runs: 1 }) },
      toolchain: { rustcVersion: () => 'rustc', directory: () => '/tc', triple: 'T' },
    },
    builds: {
      host: async (device) => (calls.push(['host', device]), '/bin'),
      library: async (device, gen) => (calls.push(['library', device, gen]), `/lib-${device}`),
      rawFlag: () => '/raw',
    },
    runner: {
      run: async (_, run) => {
        calls.push(['run', run.number, run.libraries]);
        if (failRun) throw new Error('workload failed');
        return { seconds: 2 };
      },
    },
    published: {
      store: { findByKey: () => record, profilePath: () => '/p' },
      publisher: {
        publish: () => (calls.push(['publish']), { path: '/store/p.profdata', sha256: 's', size: 7, merge: ['m'] }),
        record: (device, r) => (calls.push(['record', device, r]), []),
      },
      origin: { describe: () => ({ trained_commit: 'abc', on_main: false }) },
    },
    host: {
      files: { isFile: () => true, resetDir: () => {}, removeTree: (dir) => calls.push(['removeTree', dir]) },
      output: { clean: (dir) => calls.push(['clean', dir]) },
      stateDir: () => '/state',
      pid: 1,
      now: () => 1000,
      monotonic: () => 0,
      log: () => {},
    },
  });
  return { trainer, calls };
};

describe('experiment output', () => {
  const day = 86400;

  it('removes the experiment directories nothing reads back once their newest file is 14 days old', () => {
    const entries = [
      { name: 'bench-1', newest: 0 },
      { name: 'raw-77', newest: 0 },
      { name: 'train-2', newest: 0 },
      { name: 'ab-x', newest: 100 * day },
      { name: 'profiles', newest: 0 },
    ];
    expect(staleExperiments(entries, 100 * day + 1)).toEqual(['bench-1', 'raw-77', 'train-2']);
  });
});

describe('ProfilePublisher.record', () => {
  const D = '/s/dn2/T';
  // an in-memory store directory: path -> { json?, mtime } (seconds)
  const publisherOver = (entries, ancestry) => {
    const removed = [];
    const files = {
      readJson: (p) => entries[p]?.json,
      list: (dir) =>
        Object.keys(entries)
          .filter((p) => p.startsWith(`${dir}/`))
          .map((p) => p.slice(dir.length + 1)),
      isFile: (p) => p in entries,
      exists: (p) => p in entries,
      stamp: (p) => ({ mtimeMs: (entries[p]?.mtime ?? 0) * 1000 }),
      realpath: (p) => {
        if (p.endsWith('current.profdata')) throw new Error('no link');
        return p;
      },
      writeAtomic: (p, text) => {
        entries[p] = { json: JSON.parse(text), mtime: 1e6 };
      },
      remove: (p) => {
        removed.push(p);
        delete entries[p];
      },
      linkAtomic: () => {},
    };
    const store = new ProfileStore({ root: () => '/s', triple: 'T', files, ancestry });
    return {
      removed,
      publisher: new ProfilePublisher({ store, files, toolchain: {}, exec: () => ({}), now: () => 1e6 }),
    };
  };
  const rec = (name, more) => ({ profdata: { path: `${D}/profiles/${name}.profdata` }, name, ...more });

  it('keeps the profile of the legacy manifest the store still returns, and of a record judged on main by ancestry', () => {
    const entries = {
      [`${D}/manifest.json`]: { json: rec('m', { trained_at: 900 }), mtime: 1 },
      [`${D}/profiles/m.profdata`]: { mtime: 0 },
      [`${D}/profiles/old.profdata`]: { mtime: 0 },
      [`${D}/profiles/legacy.profdata`]: { mtime: 0 },
    };
    for (let n = 0; n < 5; n += 1) {
      entries[`${D}/by-key/b${n}.json`] = { json: rec(`b${n}`, { trained_at: n, on_main: false }), mtime: n };
      entries[`${D}/profiles/b${n}.profdata`] = { mtime: 0 };
    }
    entries[`${D}/by-key/l.json`] = { json: rec('legacy', { trained_at: 1, trained_commit: 'c1' }), mtime: 0 };
    const asked = [];
    const { publisher, removed } = publisherOver(entries, (c) => {
      asked.push(c);
      return true;
    });
    publisher.record('dn2', {
      key: 'k',
      profdata: { path: `${D}/profiles/b4.profdata` },
      trained_at: 5,
      on_main: false,
    });
    expect(asked).toEqual(['c1']);
    expect(removed).toContain(`${D}/profiles/old.profdata`);
    expect(removed).not.toContain(`${D}/profiles/m.profdata`);
    expect(removed).not.toContain(`${D}/profiles/legacy.profdata`);
  });
});

describe('TrainingOrigin', () => {
  const origin = ({ ancestor, dirty }) =>
    new TrainingOrigin({
      ancestry: () => ancestor,
      git: ([command]) => {
        if (command === 'rev-parse') return { status: 0, stdout: 'abc\n' };
        return { status: 0, stdout: dirty ? ' M tools/x.rs\n' : '' };
      },
    });

  it.each([
    ['a clean tree on main', { ancestor: true, dirty: false }, true],
    ['uncommitted edits on main', { ancestor: true, dirty: true }, false],
    ['a clean branch', { ancestor: false, dirty: false }, false],
  ])('is on main only for %s', (_, state, onMain) => {
    expect(origin(state).describe()).toEqual({ trained_commit: 'abc', on_main: onMain });
  });
});

describe('Trainer', () => {
  it('publishes and records nothing when the workload fails, and still clears its raw profiles', async () => {
    const { trainer, calls } = fakeTrainer({ failRun: true });
    await expect(trainer.train('dt2')).rejects.toThrow('workload failed');
    expect(calls.map((c) => c[0])).not.toContain('publish');
    expect(calls.map((c) => c[0])).not.toContain('record');
    expect(calls.filter((c) => c[0] === 'removeTree')).toEqual([['removeTree', '/state/raw-1']]);
  });

  it('skips a target whose stored training is current, and trains it again with force', async () => {
    const record = { profdata: { path: '/p' }, inputs: { runs: 1 }, desktop_sha256: 'D' };
    const current = fakeTrainer({ record });
    expect((await current.trainer.train('dn2')).trained).toBe(false);
    expect(current.calls.map((c) => c[0])).toEqual(['plan']);
    const forced = fakeTrainer({ record });
    expect((await forced.trainer.train('dn2', { force: true })).trained).toBe(true);
  });

  it('builds the library of the device it trains, and both libraries for `both`, each from its own core', async () => {
    const one = fakeTrainer();
    await one.trainer.train('dt2');
    expect(one.calls.filter((c) => c[0] === 'library')).toEqual([['library', 'dt2', '/g1']]);
    const both = fakeTrainer();
    await both.trainer.train('both');
    expect(both.calls.filter((c) => c[0] === 'library')).toEqual([
      ['library', 'dn2', '/g1'],
      ['library', 'dt2', '/g2'],
    ]);
    expect(both.calls.find((c) => c[0] === 'run')[2]).toEqual({ dn2: '/lib-dn2', dt2: '/lib-dt2' });
  });

  it('records when and where it trained: the commit and whether it is on main', async () => {
    const { trainer, calls } = fakeTrainer();
    await trainer.train('dt2', { runs: 2 });
    const [, , written] = calls.find((c) => c[0] === 'record');
    expect(written).toMatchObject({ trained_at: 1000, trained_commit: 'abc', on_main: false, profdata: { size: 7 } });
    expect(calls.filter((c) => c[0] === 'run').map((c) => c[1])).toEqual([1, 2]);
  });
});

describe('TrainingPreflight', () => {
  const preflight = ({ supportsPgo = true, installed = true, dist = true, plan } = {}) =>
    new TrainingPreflight({
      toolchain: { supportsPgo, installed: () => installed, directory: () => '/tc', name: 'N' },
      cores: { select: () => ({ gen: '/g' }) },
      plans: {
        load: () => {
          if (plan) throw new Error(plan);
          return { kind: 'coupled' };
        },
      },
      files: { isFile: () => dist },
      root: '/r',
    });

  it('returns the cores and the plan when everything is there', () => {
    expect(preflight().check('dt2')).toEqual({ cores: { gen: '/g' }, plan: { kind: 'coupled' } });
  });

  it.each([
    ['an unsupported host', { supportsPgo: false }, 'only set up for aarch64 macOS'],
    ['a missing toolchain', { installed: false }, 'rustup toolchain install N'],
    ['the missing desktop UI of dn2', { dist: false }, 'mise run workbench:inputs'],
    ['missing private inputs', { plan: 'missing private inputs:\n  x' }, 'missing private inputs'],
  ])('refuses %s with one message that names the device and the fix', (_, options, fix) => {
    expect(() => preflight(options).check('dn2')).toThrow(`cannot train dn2: `);
    expect(() => preflight(options).check('dn2')).toThrow(fix);
  });
});
