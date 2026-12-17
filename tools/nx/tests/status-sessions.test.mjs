// Claude session titles and names from fake transcript text, and the session rows over fake process tables.
import { describe, expect, it } from 'vitest';
import { readSessions } from '../status/sessions.mjs';
import { SessionTitles, extractName, extractTitle } from '../status/titles.mjs';
import { laneLabel, sessionLabel, sessionRow, sessionRuns } from '../status/web/sessionsview.js';

const A = '/lanes/alpha';
const B = '/lanes/beta';
const proc = (pid, ppid, command) => ({ pid, ppid, cpu: 0, rssKb: 0, ageS: 100 - pid, command });

describe('title and name extraction', () => {
  const lines = [
    '{"type":"user","message":"hello This session is old-name. thanks"}',
    '{"type":"ai-title","aiTitle":"First title"}',
    '{"type":"user","message":"This session is digitakt2-c0\\nrest"}',
    '{"type":"ai-title","aiTitle":"Test \\"performance\\" optimization"}',
  ].join('\n');

  it('takes the last aiTitle, unescaped, and the last session name', () => {
    expect(extractTitle(lines)).toBe('Test "performance" optimization');
    expect(extractName(lines)).toBe('digitakt2-c0');
    expect(extractName('This session is old-name. ok')).toBe('old-name');
  });

  it('finds nothing in text without them', () => {
    expect(extractTitle('{"a":1}')).toBeUndefined();
    expect(extractName('This session is `<name>`')).toBeUndefined();
  });

  it('caches per pid for 60 s, falls back to the transcript start for the name, forgets dead pids', () => {
    let reads = 0;
    const io = {
      sessionId: (pid) => (pid === 1 ? 'id1' : undefined),
      tail: () => {
        reads += 1;
        return '{"aiTitle":"T"}';
      },
      head: () => 'This session is head-name',
    };
    const titles = new SessionTitles(io);
    expect(titles.get([1, 2], 0)).toEqual({
      1: { title: 'T', name: 'head-name' },
      2: { title: undefined, name: undefined },
    });
    titles.get([1], 59_000);
    expect(reads).toBe(1);
    titles.get([1], 60_000);
    expect(reads).toBe(2);
    titles.get([], 61_000);
    titles.get([1], 62_000);
    expect(reads).toBe(3);
  });
});

describe('session rows', () => {
  const table = [
    proc(1, 0, '/Users/u/.local/bin/claude --resume'),
    proc(2, 1, '/bin/zsh -c x'),
    proc(3, 2, `node ${A}/tools/nx/gate.mjs --level all`),
    proc(4, 3, `node ${A}/node_modules/nx/bin/nx.js affected`),
    proc(5, 4, 'sh -c run'),
    proc(6, 5, `node ${B}/x.js`),
    proc(7, 0, '/Users/u/.local/bin/claude --resume'),
  ];
  const extra = { 5: { task: 'p:build' }, 6: { task: 'q:test' }, 4: { task: 'p:build' } };
  const titles = { 1: { title: 'Test performance optimization', name: 'digitakt2-c0' } };
  const cwds = { 1: '/main', 7: B };
  const rows = readSessions({ procs: table, cwds, worktrees: ['/main', A, B], extra, titles });

  it('maps a session to its lanes, tasks and the gate below it', () => {
    const s = rows.find((r) => r.pid === 1);
    expect(s).toMatchObject({ title: 'Test performance optimization', name: 'digitakt2-c0', gate: true });
    expect(s.lanes.toSorted()).toEqual([A, B]);
    expect(s.tasks).toEqual(['p:build', 'q:test']);
    const idle = rows.find((r) => r.pid === 7);
    expect(idle).toMatchObject({ title: undefined, gate: false, tasks: [], lanes: [B] });
  });

  it('words the label, the lane label and what it runs', () => {
    const s = rows.find((r) => r.pid === 1);
    expect(sessionLabel(s)).toBe('Test performance optimization · digitakt2-c0');
    expect(sessionLabel(rows.find((r) => r.pid === 7))).toBe('claude session · pid 7');
    expect(laneLabel({ name: 'gate-throughput', branch: 'tools/gate-throughput' })).toBe(
      'gate-throughput · tools/gate-throughput',
    );
    expect(laneLabel({ name: 'x' })).toBe('x');
    expect(sessionRuns(s, { state: 'held', pr: 914 })).toBe('merge gate #914; p:build, q:test');
    expect(sessionRuns(s, { state: 'free' })).toBe('merge gate; p:build, q:test');
    expect(sessionRuns({ tasks: [] }, undefined)).toBe('idle');
    expect(sessionRuns({ tasks: ['a', 'b', 'c', 'd', 'e'] })).toBe('a, b, c +2 more');
    expect(sessionRow(s, undefined)).toMatchObject({ home: 'main', lanes: 'alpha, beta' });
  });
});
