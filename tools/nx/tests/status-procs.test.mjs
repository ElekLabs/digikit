// Process grouping and attribution, the outside-load alert rules, the "other" CPU split and the merge slot queue text,
// over fake process tables and samples. No process is read.
import { describe, expect, it } from 'vitest';
import { AlertState } from '../status/alerts.mjs';
import { queueEntry } from '../status/mergeslot.mjs';
import { parsePs, parsePsEnv } from '../status/processes.mjs';
import { groupProcesses, outsideGroups } from '../status/proctop.mjs';
import { splitOther } from '../status/web/layout.js';
import { formatQueue, formatQueueEntry } from '../status/web/queue.js';
import { topRow } from '../status/web/topprocs.js';
import { alertCards } from '../status/web/alertcards.js';

const A = '/lanes/alpha';
const proc = (pid, ppid, cpu, command, ageS = 100) => ({ pid, ppid, cpu, rssKb: 0, ageS, command });

describe('merge slot queue text', () => {
  it('formats objects, strings and numbers', () => {
    expect(formatQueueEntry({ by: 'digitakt2-c0', pr: 913, paused: true })).toBe('#913 (digitakt2-c0) paused');
    expect(formatQueueEntry({ by: 'test-architecture', pr: null, branch: 'fix/x' })).toBe('fix/x (test-architecture)');
    expect(formatQueueEntry({ by: 'someone' })).toBe('someone');
    expect(formatQueueEntry({ pr: 7 })).toBe('#7');
    expect(formatQueueEntry('plain')).toBe('plain');
    expect(formatQueueEntry(912)).toBe('#912');
    expect(formatQueue([{ by: 'a', pr: 1 }, 2, 'c'])).toBe('#1 (a), #2, c');
    expect(formatQueue(undefined)).toBe('');
  });

  it('reads the writer entries as objects and tolerates strings and numbers', () => {
    expect(queueEntry({ by: 'a', pr: 1, paused: true, extra: 1 })).toEqual({
      by: 'a',
      pr: 1,
      branch: undefined,
      paused: true,
    });
    expect(queueEntry(5)).toEqual({ pr: 5 });
    expect(queueEntry('s')).toEqual({ by: 's' });
  });
});

describe('ps environment', () => {
  it('reads the tty and the Nx task of each process', () => {
    const text = [
      '  10 ttys003 node x NX_TASK_TARGET_PROJECT=core/a NX_TASK_TARGET_TARGET=test-host HOME=/h',
      '  11 ??      /usr/bin/yes HOME=/h',
      '  12 ??      cmd NX_TASK_TARGET_PROJECT=only',
    ].join('\n');
    expect(parsePsEnv(text)).toEqual({
      10: { tty: 'ttys003', task: 'core/a:test-host' },
      11: { tty: undefined, task: undefined },
      12: { tty: undefined, task: undefined },
    });
  });
});

describe('process groups', () => {
  const table = [
    proc(1, 0, 0, '/sbin/launchd'),
    proc(2, 1, 1, '/bin/zsh -l'),
    ...Array.from({ length: 11 }, (_, i) => proc(100 + i, 2, 63, '/usr/bin/yes')),
    proc(3, 1, 150, `node ${A}/node_modules/.bin/nx run x`),
    proc(4, 3, 100, '/home/u/.cargo/bin/cargo build'),
    proc(5, 4, 200, 'rustc --crate-name foo src/lib.rs'),
    proc(6, 1, 130, '/System/Library/Frameworks/Metadata.framework/Support/mds_stores'),
  ];
  const extra = { 3: { task: 'p:build' }, 2: { tty: 'ttys003' }, 100: { tty: 'ttys003' } };
  const rows = groupProcesses({ procs: table, worktrees: [A], roots: [], extra });

  it('groups identical outside commands and sums their cores', () => {
    const yes = rows.find((r) => r.name === 'yes');
    expect(yes).toMatchObject({ count: 11, scope: 'user app', lane: '', tty: 'ttys003' });
    expect(yes.cores).toBeCloseTo(6.93, 2);
    expect(yes.parent).toEqual({ pid: 2, name: 'zsh' });
    expect(topRow(yes).name).toBe('yes ×11');
  });

  it('attributes build work to its lane and Nx task through the ancestors', () => {
    const rustc = rows.find((r) => r.name === 'rustc');
    expect(rustc).toMatchObject({ lane: A, task: 'p:build', scope: 'lane', count: 1 });
    expect(topRow(rustc).where).toBe('alpha · p:build');
    expect(rows.some((r) => r.lane === '' && /rustc|cargo/.test(r.name))).toBe(false);
  });

  it('labels outside processes system or user app and sorts by cores', () => {
    expect(rows.find((r) => r.name === 'mds_stores').scope).toBe('system');
    expect(rows.map((r) => r.cores)).toEqual([...rows.map((r) => r.cores)].sort((a, b) => b - a));
  });

  it('keeps outside groups of one core or more for the sample, none for lane work', () => {
    const out = outsideGroups(rows);
    expect(out.map((r) => r.name)).toEqual(['yes', 'mds_stores']);
  });

  it('parses a real-shaped ps table', () => {
    expect(parsePs('  5  1  1.5  100 01:00 /usr/bin/yes')).toHaveLength(1);
  });
});

describe('outside load alerts', () => {
  const T0 = Date.parse('2026-12-02T07:00:00Z');
  const group = (name, cores, over = {}) => ({
    name,
    count: 11,
    cores,
    pid: 100,
    parent: { pid: 2, name: 'zsh' },
    tty: 'ttys003',
    scope: 'user app',
    ...over,
  });
  const sample = (at, outside, waiting = []) => ({
    at,
    cores: 16,
    idle: 0,
    busy: 90,
    emu: { budgeted: 0, actual: 0, budget: 12 },
    laneCpu: {},
    slots: [],
    waiting,
    runs: [],
    sessions: [],
    orphans: [],
    outside,
  });
  const ids = (alerts) => alerts.map((a) => a.id);

  it('fires after a minute at 2 cores or more, naming the process, and resets below 2', () => {
    const state = new AlertState();
    const waiting = [{ lane: A, target: 't', reason: 'idle 1.0 < 7' }];
    expect(ids(state.observe(sample(T0, [group('yes', 6.9)], waiting)))).toEqual([]);
    expect(ids(state.observe(sample(T0 + 60_000, [group('yes', 6.9)], waiting)))).toEqual([]);
    const fired = state.observe(sample(T0 + 61_000, [group('yes', 6.9)], waiting));
    expect(fired).toHaveLength(1);
    expect(fired[0]).toMatchObject({
      id: 'outside-cpu',
      text: 'yes ×11 uses 6.9 cores outside any lane; gate tasks wait on machine busy',
    });
    expect(ids(state.observe(sample(T0 + 70_000, [group('yes', 1.9)])))).toEqual([]);
    expect(ids(state.observe(sample(T0 + 140_000, [group('yes', 6.9)])))).toEqual([]);
  });

  it('leaves out the gate clause when nothing waits on the machine', () => {
    const state = new AlertState();
    state.observe(sample(T0, [group('yes', 3)]));
    const [a] = state.observe(sample(T0 + 90_000, [group('yes', 3)]));
    expect(a.text).toBe('yes ×11 uses 3.0 cores outside any lane');
  });

  it('gives Spotlight indexers their own softer card above one core, with no wait', () => {
    const state = new AlertState();
    const idx = group('mds_stores', 1.3, { count: 1, scope: 'system' });
    expect(ids(state.observe(sample(T0, [idx])))).toEqual(['system-indexer']);
    expect(ids(state.observe(sample(T0, [{ ...idx, cores: 1 }])))).toEqual([]);
    expect(ids(state.observe(sample(T0 + 200_000, [{ ...idx, cores: 5 }])))).toEqual(['system-indexer']);
  });

  it('cards say who started the process, and old samples without outside groups raise nothing', () => {
    const state = new AlertState();
    state.observe(sample(T0, [group('yes', 6.9)]));
    const s = sample(T0 + 90_000, [group('yes', 6.9)]);
    s.alerts = state.observe(s);
    const [card] = alertCards(s);
    expect(card.next).toBe('Find who started it: pid 100, parent zsh (pid 2), tty ttys003.');
    const old = sample(T0, undefined);
    expect(ids(new AlertState().observe(old))).toEqual([]);
    const spot = sample(T0 + 90_000, [group('mdworker_shared', 2, { count: 3, scope: 'system' })]);
    spot.alerts = new AlertState().observe(spot);
    expect(alertCards(spot)[0].next).toMatch(/Spotlight/);
  });
});

describe('other CPU split', () => {
  const s = (other, top) => ({ at: 0, laneCpu: { '': other, '/lanes/alpha': 2 }, otherTop: top });
  it('names the three biggest commands over the window and sums the rest', () => {
    const samples = [
      s(10, [
        { name: 'yes', cores: 6 },
        { name: 'mds', cores: 1 },
        { name: 'a', cores: 0.5 },
        { name: 'b', cores: 0.2 },
      ]),
      s(2, [
        { name: 'mds', cores: 1 },
        { name: 'a', cores: 0.5 },
      ]),
    ];
    const { samples: out, keys } = splitOther(samples, 3);
    expect(keys).toEqual(['~yes', '~mds', '~a', '~rest']);
    expect(out[0].laneCpu).toMatchObject({ '/lanes/alpha': 2, '~yes': 6, '~mds': 1, '~a': 0.5 });
    expect(out[0].laneCpu['~rest']).toBeCloseTo(2.5);
    expect(out[0].laneCpu['']).toBeUndefined();
    expect(out[1].laneCpu['~yes']).toBe(0);
    expect(out[1].laneCpu['~rest']).toBeCloseTo(0.5);
  });
  it('changes nothing for samples without command names', () => {
    const samples = [{ at: 0, laneCpu: { '': 1 } }];
    expect(splitOther(samples)).toEqual({ samples, keys: [] });
  });
});
