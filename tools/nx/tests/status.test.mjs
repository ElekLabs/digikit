// The classification of tools/nx/status: slot holders, waiters, over-by, stale pids, leftovers and WHY IDLE, over a fake
// process table and fake files (no real process or build artifact is read).
import { describe, expect, it } from 'vitest';
import { MODE_CORES } from '../resources.mjs';
import { busyShare } from '../status/machine.mjs';
import { etimeSeconds, laneOfPath, parseLsofCwd, parsePs } from '../status/processes.mjs';
import { resolveCwds } from '../status/system.mjs';
import { takeSnapshot } from '../status/snapshot.mjs';
import { whyIdle } from '../status/why.mjs';

const NOW = Date.parse('2026-12-01T10:00:00Z');
const LANE = '/lanes/alpha';
const SLOTS = '/clone/.git/emu-slots';

const fakeIo = (files, alivePids) => ({
  readdir: (dir) => {
    const names = Object.keys(files)
      .filter((f) => f.startsWith(`${dir}/`) && !f.slice(dir.length + 1).includes('/'))
      .map((f) => f.slice(dir.length + 1));
    return names.length ? names : undefined;
  },
  read: (file) => files[file],
  alive: (pid) => alivePids.includes(pid),
});

const ps = (rows) =>
  rows.map(([pid, ppid, cpu, rss, etime, cmd]) => `${pid} ${ppid} ${cpu} ${rss} ${etime} ${cmd}`).join('\n');

const deps = (over = {}) => ({
  io: fakeIo({}, []),
  now: NOW,
  ps: '',
  self: 1,
  worktrees: [LANE, '/lanes/beta'],
  slotDir: SLOTS,
  benchDir: '/clone/out/.benchlock.d',
  cores: { total: 16, performance: 12, efficiency: 4 },
  load: 3,
  busy: { overall: 20 },
  capacity: 12,
  reserve: 4,
  ...over,
});

const holder = (pid, target, ageS, mode = 'zero', cores = 1) => ({
  [`${SLOTS}/slot-${pid}`]: String(pid),
  [`${SLOTS}/holder-${pid}.json`]: JSON.stringify({ target, lane: LANE, mode, cores, at: NOW - ageS * 1000 }),
});

describe('process table', () => {
  it('parses etime and ps rows', () => {
    expect(etimeSeconds('02-02:30:23')).toBe(2 * 86400 + 2 * 3600 + 30 * 60 + 23);
    expect(etimeSeconds('12:56')).toBe(776);
    expect(parsePs('  12 1 3.5 4096 00:05 /usr/bin/x --flag a b')).toEqual([
      { pid: 12, ppid: 1, cpu: 3.5, rssKb: 4096, ageS: 5, command: '/usr/bin/x --flag a b' },
    ]);
  });
});

describe('busy share', () => {
  const cpu = (idle, busy) => ({ times: { idle, user: busy } });
  it('splits performance and efficiency cores by their order', () => {
    const before = [cpu(0, 0), cpu(0, 0), cpu(0, 0)];
    const after = [cpu(0, 100), cpu(100, 0), cpu(50, 50)];
    expect(busyShare(before, after, { performance: 2, efficiency: 1 })).toEqual({ overall: 50, p: 50, e: 50 });
    expect(busyShare(before, after, { performance: 3, efficiency: 0 })).toEqual({ overall: 50 });
  });
});

describe('snapshot', () => {
  it('classifies holders with cpu of the emulator below them, last pass and over-by', () => {
    const files = {
      ...holder(100, 'p:test-device--a', 400),
      ...holder(200, 'p:test-device--b', 100, 'sharc', 3),
      [`${SLOTS}/durations/p_test-device--a`]: '200',
      [`${SLOTS}/durations/p_test-device--b`]: '200',
    };
    const s = takeSnapshot(
      deps({
        io: fakeIo(files, [100, 200]),
        ps: ps([
          [100, 50, 0, 5000, '07:00', 'node tools/devtools/emu-slot.mjs -- x'],
          [101, 100, 0, 5000, '07:00', 'node vitest'],
          [102, 101, 87.5, 90000, '07:00', '/o/release/digi-emud --run-dir /tmp/r'],
          [200, 50, 0, 5000, '01:40', 'node tools/devtools/emu-slot.mjs -- y'],
          [202, 200, 250, 90000, '01:40', '/o/release/digi-emud-nodsp --run-dir /tmp/s'],
        ]),
      }),
    );
    const [a, b] = s.emulators.toSorted((x, y) => x.pid - y.pid);
    expect(a).toMatchObject({
      target: 'p:test-device--a',
      cpu: 87.5,
      lastPassS: 200,
      over: true,
      overByS: 200,
      emulatorPids: [102],
    });
    expect(b).toMatchObject({ mode: 'sharc', cores: 3, cpu: 250, over: false, overByS: undefined });
    expect(s.machine.emulatorCores).toEqual({ used: 4, budget: 12 });
    expect(s.machine.admit).toEqual({ zero: 4 + MODE_CORES.zero, sharc: 4 + MODE_CORES.sharc });
  });

  it('ignores holders and waiters with dead pids, and holders without identity still show', () => {
    const files = {
      ...holder(100, 't:a', 10),
      [`${SLOTS}/slot-1`]: '555', // old-format lock, live pid, no sidecar
      [`${SLOTS}/slot-2`]: '999', // dead
      [`${SLOTS}/wait-777.1`]: JSON.stringify({ at: NOW - 5000, cores: 1 }),
      [`${SLOTS}/wait-888.1`]: JSON.stringify({ at: NOW - 5000, cores: 1 }), // dead waiter
    };
    const s = takeSnapshot(deps({ io: fakeIo(files, [100, 555, 777]) }));
    expect(s.emulators.map((e) => e.pid).toSorted()).toEqual([100, 555]);
    expect(s.emulators.find((e) => e.pid === 555)).toMatchObject({ target: undefined, mode: 'zero', cores: 1 });
    expect(s.waiting.map((w) => w.pid)).toEqual([777]);
  });

  it('reads waiters with their decision and longest wait first', () => {
    const files = {
      [`${SLOTS}/wait-1.1`]: JSON.stringify({
        at: NOW - 10_000,
        cores: 3,
        target: 'x:t',
        lane: LANE,
        mode: 'sharc',
        decision: { idle: 5.2, needed: 7, reason: 'idle 5.2 < 7 (reserve 4 + 3)' },
      }),
      [`${SLOTS}/wait-2.1`]: JSON.stringify({ at: NOW - 60_000, cores: 1, target: 'y:t', lane: LANE }),
      [`${SLOTS}/wait-2.1.tmp`]: '{',
    };
    const s = takeSnapshot(deps({ io: fakeIo(files, [1, 2]) }));
    expect(s.waiting.map((w) => w.target)).toEqual(['y:t', 'x:t']);
    expect(s.waiting[1]).toMatchObject({ mode: 'sharc', idle: 5.2, needed: 7, waitedS: 10 });
    expect(s.why).toContain('idle 5.2 < 7');
  });

  it('matches a launcher to its log by pid and counts tasks', () => {
    const log = '✔  nx run a:test-host\n✖  nx run b:test-host\n✔  nx run c:lint  [local cache]\n';
    const files = { [`${LANE}/out/runs/nx/2026-12-01T09-00-00-000Z-4242.log`]: log };
    const s = takeSnapshot(
      deps({
        io: fakeIo(files, []),
        ps: ps([
          [4242, 1, 1, 90000, '10:00', `node tools/nx/nx.mjs run-many -t test-host`],
          [4243, 4242, 0, 1, '10:00', 'node tools/nx/nx.mjs child'],
        ]),
      }),
    );
    expect(s.runs).toHaveLength(1);
    expect(s.runs[0]).toMatchObject({ pid: 4242, lane: LANE, ageS: 600, tasks: { ok: 2, fail: 1, cached: 1 } });
  });

  it('reports locks without deleting stale files and finds benchlock waiters', () => {
    const dir = '/clone/out/.benchlock.d';
    const files = {
      [`${dir}/10.0.json`]: JSON.stringify({ pid: 10, mode: 'shared', label: 'nx', start: NOW / 1000 - 30 }),
      [`${dir}/11.0.json`]: JSON.stringify({ pid: 11, mode: 'exclusive', label: 'old', start: 1 }),
    };
    const s = takeSnapshot(
      deps({
        io: fakeIo(files, [10]),
        ps: ps([[20, 1, 0, 100, '00:09', 'python -m tools.devtools.benchlock run --exclusive -- bench']]),
      }),
    );
    expect(s.locks.holders).toEqual([{ pid: 10, mode: 'shared', label: 'nx', ageS: 30 }]);
    expect(s.locks.waiting.map((w) => w.pid)).toEqual([20]);
  });

  it('separates devreload run dirs from orphans and ignores emulators that burn cpu or have a parent', () => {
    const e = '/o/release/digi-emud';
    const s = takeSnapshot(
      deps({
        ps: ps([
          [1001, 1, 0, 8000, '01-00:00:00', `${e} --run-dir /c/out/runs/patchkit/run-devreload-x`],
          [1002, 1, 0, 4000, '01-00:00:00', `${e} --run-dir /tmp/digi-run-abc`],
          [1003, 1, 12, 4000, '01:00', `${e} --run-dir /tmp/live`],
          [1004, 77, 0, 4000, '01:00', `${e} --run-dir /tmp/child`],
          [
            1005,
            1,
            3,
            600000,
            '05:00:00',
            `node --conditions development ${LANE}/node_modules/.pnpm/nx@24.0.3/node_modules/nx/dist/src/daemon/server/start.js`,
          ],
        ]),
      }),
    );
    expect(s.leftovers.devreload.map((p) => p.pid)).toEqual([1001]);
    expect(s.leftovers.orphans.map((p) => p.pid)).toEqual([1002]);
    expect(s.leftovers.daemons).toMatchObject([{ pid: 1005, lane: LANE, rssKb: 600000 }]);
  });

  it('lists cargo and busy processes that are not below a slot holder', () => {
    const files = holder(100, 't:a', 10);
    const s = takeSnapshot(
      deps({
        io: fakeIo(files, [100]),
        ps: ps([
          [100, 5, 0, 100, '00:10', 'node emu-slot.mjs'],
          [101, 100, 99, 100, '00:10', 'node busy-under-holder'],
          [300, 1, 160, 100, '00:10', `/h/.cargo/bin/rustc --crate-name x ${LANE}/src/lib.rs`],
          [301, 1, 70, 100, '00:10', 'ffmpeg -i a b'],
          [302, 1, 20, 100, '00:10', 'quiet'],
        ]),
      }),
    );
    expect(s.other.build.map((p) => [p.pid, p.lane])).toEqual([[300, LANE]]);
    expect(s.other.busy.map((p) => p.pid)).toEqual([301]);
  });
});

describe('why idle', () => {
  const base = { emulators: [], waiting: [], runs: [], other: { build: [], busy: [] } };
  it('names the tail when nothing waits and emulators still run', () => {
    expect(whyIdle({ ...base, emulators: [{ target: 'p:t--a' }, { pid: 9 }] })).toBe('tail: p:t--a, pid 9');
  });
  it('gives the idle numbers and the biggest other load for waiters blocked on the idle check', () => {
    const line = whyIdle({
      ...base,
      waiting: [{ idle: 3.2, needed: 7 }],
      other: { build: [{ cpu: 400, command: 'rustc x', lane: '/l/a' }], busy: [] },
    });
    expect(line).toBe('1 waiting on the idle check: idle 3.2 < 7; biggest other load: rustc x 400% in /l/a');
  });
  it('gives the other reasons and the empty cases', () => {
    expect(whyIdle({ ...base, waiting: [{ reason: 'behind a higher-priority waiter' }] })).toContain(
      'behind a higher-priority waiter',
    );
    expect(whyIdle({ ...base, runs: [{}] })).toContain('need no slot');
    expect(whyIdle(base)).toBe('nothing running');
  });
});

describe('runs under a shell root', () => {
  const SHELL = "sh -c trap 'x' INT; node tools/nx/nx.mjs run core/scenarios:rust-tests";
  const run = (extra = {}) =>
    takeSnapshot(
      deps({
        ps: ps([
          [50, 1, 0, 100, '05:00', SHELL],
          [51, 50, 1, 100, '05:00', 'node tools/nx/nx.mjs run core/scenarios:rust-tests'],
        ]),
        ...extra,
      }),
    ).runs;

  it('takes the lane from the working directory and shows the launcher, not the shell', () => {
    const files = {
      [`${LANE}/out/runs/nx/2026-12-01T09-00-00-000Z-51.log`]: '✔  nx run a:t\n',
      [`${LANE}/out/runs/nx/2026-12-01T08-00-00-000Z-9.log`]: '✖  nx run old:t\n',
    };
    const [r] = run({ io: fakeIo(files, []), cwds: { 50: `${LANE}/packages/x`, 51: `${LANE}/packages/x` } });
    expect(r).toMatchObject({ pid: 50, lane: LANE, command: 'tools/nx/nx.mjs run core/scenarios:rust-tests' });
    expect(r.log).toMatch(/-51\.log$/);
    expect(r.tasks).toMatchObject({ ok: 1, fail: 0 });
  });

  it('falls back to the newest log of the lane when no log carries a pid of the run', () => {
    const files = {
      [`${LANE}/out/runs/nx/2026-12-01T09-00-00-000Z-7.log`]: '✔  nx run new:t\n✔  nx run new2:t\n',
      [`${LANE}/out/runs/nx/2026-12-01T08-00-00-000Z-9.log`]: '✖  nx run old:t\n',
    };
    const [r] = run({ io: fakeIo(files, []), cwds: { 50: LANE } });
    expect(r.log).toMatch(/09-00-00-000Z-7\.log$/);
    expect(r.tasks.ok).toBe(2);
  });

  it('keeps the run without a lane when nothing names one', () => {
    expect(run()[0]).toMatchObject({ lane: undefined, log: undefined, tasks: undefined });
  });

  it('parses lsof cwd output, matches paths to worktrees and asks lsof only for new pids', () => {
    expect(parseLsofCwd('p12\nfcwd\nn/a/b\np13\nfcwd\nn/c\n')).toEqual({ 12: '/a/b', 13: '/c' });
    expect(laneOfPath('/lanes/alpha/x/y', ['/lanes', '/lanes/alpha'])).toBe('/lanes/alpha');
    expect(laneOfPath('/lanes/alphabet', ['/lanes/alpha'])).toBeUndefined();
    const procs = parsePs(
      ps([
        [50, 1, 0, 1, '01:00', SHELL],
        [60, 1, 0, 1, '01:00', '/Users/x/.local/bin/claude'],
        [70, 1, 0, 1, '01:00', 'unrelated'],
      ]),
    );
    const asked = [];
    const out = resolveCwds(procs, { 50: '/kept', 99: '/gone' }, (pids) => {
      asked.push(pids);
      return 'p60\nn/new\n';
    });
    expect(asked).toEqual([[60]]);
    expect(out).toEqual({ 50: '/kept', 60: '/new' });
  });
});

describe('why idle: the budget and other load', () => {
  const machine = (used, budget, busy = 30) => ({ emulatorCores: { used, budget }, busy: { overall: busy } });
  const base = { emulators: [], waiting: [], runs: [], other: { build: [], busy: [] } };
  it('says budget full with budgeted against actual emulator cores', () => {
    const line = whyIdle({
      ...base,
      machine: machine(10, 12),
      emulators: [
        { target: 'a', cpu: 150 },
        { target: 'b', cpu: 100 },
      ],
      waiting: [{ reason: 'cores 10 in use + 3 > budget 12' }],
    });
    expect(line).toBe(
      'budget full, 1 waiting on the core budget: 10 of 12 cores budgeted, 2.5 in use by the emulators',
    );
  });
  it('does not say nothing running while other load uses the machine', () => {
    const busy = whyIdle({ ...base, machine: machine(0, 12, 60) });
    expect(busy).toContain('no runs of ours');
    expect(busy).toContain('60% busy');
    const withLoad = whyIdle({
      ...base,
      machine: machine(0, 12, 5),
      other: { build: [{ cpu: 300, command: 'rustc x', lane: '/l/a' }], busy: [] },
    });
    expect(withLoad).toContain('rustc x 300%');
    expect(whyIdle({ ...base, machine: machine(0, 12, 3) })).toBe('nothing running');
  });
});

describe('sessions', () => {
  it('lists interactive claude processes per worktree and skips daemons and helpers', () => {
    const s = takeSnapshot(
      deps({
        ps: ps([
          [10, 1, 0, 1, '02:00:00', '/Users/x/.local/bin/claude'],
          [11, 1, 0, 1, '00:10', '/Users/x/.local/bin/claude --resume'],
          [12, 1, 0, 1, '05:00', 'claude bg-spare --bg-spare /tmp/s.sock'],
          [13, 1, 0, 1, '05:00', '/Users/x/.local/bin/claude daemon run --origin transient'],
          [14, 1, 0, 1, '05:00', '/Users/x/.local/bin/claude --chrome-native-host'],
          [15, 1, 0, 1, '05:00', '/Applications/Claude.app/Contents/MacOS/Claude'],
          [16, 1, 0, 1, '01:00', 'claude'],
        ]),
        cwds: { 10: `${LANE}/tools`, 11: '/lanes/beta', 16: '/elsewhere' },
      }),
    );
    expect(s.sessions).toMatchObject([
      { pid: 10, lane: LANE, lanes: [LANE], cwd: `${LANE}/tools`, ageS: 7200 },
      { pid: 16, lane: undefined, lanes: [], cwd: '/elsewhere', ageS: 60 },
      { pid: 11, lane: '/lanes/beta', lanes: ['/lanes/beta'], cwd: '/lanes/beta', ageS: 10 },
    ]);
  });
});

describe('slot holder cpu by process kind', () => {
  it('counts every process below the holder and names the kinds', () => {
    const files = { ...holder(100, 'p:test-device--a', 10, 'sharc', 3), [`${SLOTS}/slot-9`]: '' };
    const s = takeSnapshot(
      deps({
        io: fakeIo(files, [100]),
        ps: ps([
          [100, 5, 1, 100, '00:10', 'node tools/devtools/emu-slot.mjs -- x'],
          [101, 100, 2, 100, '00:10', 'uv run python -m tools.emulator.coupled scenario a'],
          [102, 101, 150, 100, '00:10', '/o/release/coupled-run --scenario a'],
          [103, 101, 140, 100, '00:10', '/o/release/coupled-run --scenario b'],
          [104, 100, 80, 100, '00:10', '/h/.cargo/bin/rustc --crate-name x'],
          [105, 100, 20, 100, '00:10', '/o/release/digi-emud --run-dir /r'],
          [999, 1, 400, 100, '00:10', 'unrelated'],
        ]),
      }),
    );
    const [h] = s.emulators;
    expect(h.cpu).toBe(393);
    expect(h.kinds).toEqual({
      other: { cpu: 1, n: 1 },
      'coupled-run': { cpu: 292, n: 3 },
      cargo: { cpu: 80, n: 1 },
      'digi-emud': { cpu: 20, n: 1 },
    });
  });
});

describe('sessions in the lanes their work runs in', () => {
  const MAIN = '/main';
  const snap = (rows, cwds, files = {}, alive = []) =>
    takeSnapshot(deps({ worktrees: [MAIN, LANE, '/lanes/beta'], io: fakeIo(files, alive), ps: ps(rows), cwds }));

  it('moves a main-checkout session to the lanes of its descendants, and keeps main when nothing runs elsewhere', () => {
    const s = snap(
      [
        [10, 1, 0, 1, '01:00', '/u/.local/bin/claude'],
        [11, 10, 0, 1, '01:00', '/bin/zsh -c eval cd stuff'],
        [12, 11, 0, 1, '01:00', `node ${LANE}/node_modules/.bin/vitest`],
        [13, 10, 0, 1, '01:00', '/bin/zsh -c other'],
        [20, 1, 0, 1, '01:00', '/u/.local/bin/claude'],
        [21, 20, 0, 1, '01:00', '/bin/zsh -c x'],
        [30, 1, 0, 1, '01:00', '/u/.local/bin/claude'],
        [31, 30, 5, 1, '01:00', 'node tools/devtools/emu-slot.mjs'],
      ],
      { 10: MAIN, 13: '/lanes/beta/x', 20: MAIN, 21: MAIN, 30: MAIN },
      { [`${SLOTS}/slot-31`]: '31', [`${SLOTS}/holder-31.json`]: JSON.stringify({ lane: '/lanes/beta', at: NOW }) },
      [31],
    );
    const by = Object.fromEntries(s.sessions.map((c) => [c.pid, c.lanes]));
    expect(by[10].toSorted()).toEqual([LANE, '/lanes/beta']); // a command names alpha, a shell sits in beta
    expect(by[20]).toEqual([MAIN]); // its shell is in main too: nothing elsewhere
    expect(by[30]).toEqual(['/lanes/beta']); // a slot holder of beta below it
  });

  it('attributes cpu below such a session to the lane of the shell directory, and names the top unattributed programs', () => {
    const s = snap(
      [
        [10, 1, 0, 1, '01:00', '/u/.local/bin/claude'],
        [13, 10, 0, 1, '01:00', '/bin/zsh -c other'],
        [14, 13, 300, 1, '01:00', 'cargo build'],
        [50, 1, 150, 1, '01:00', '/Applications/Chromium.app/Contents/MacOS/Chromium --type=gpu'],
        [51, 1, 40, 1, '01:00', '/usr/bin/ffmpeg -i a'],
      ],
      { 10: MAIN, 13: '/lanes/beta' },
    );
    expect(s.laneCpu['/lanes/beta']).toBeCloseTo(3);
    expect(s.laneCpu['']).toBeCloseTo(1.9);
    expect(s.otherTop).toEqual([
      { name: 'Chromium', cores: 1.5 },
      { name: 'ffmpeg', cores: 0.4 },
    ]);
  });
});

describe('cwd resolution for session shells', () => {
  it('also asks for the shells below a claude session, not for other shells', () => {
    const procs = parsePs(
      ps([
        [10, 1, 0, 1, '01:00', '/u/.local/bin/claude'],
        [11, 10, 0, 1, '01:00', '/bin/zsh -c work'],
        [12, 11, 0, 1, '01:00', 'node build.js'],
        [90, 1, 0, 1, '01:00', '/bin/zsh -c unrelated'],
      ]),
    );
    const asked = [];
    resolveCwds(procs, {}, (pids) => {
      asked.push(pids);
      return '';
    });
    expect(asked).toEqual([[10, 11]]);
  });
});
