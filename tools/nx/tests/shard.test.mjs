import { describe, expect, it } from 'vitest';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { readDurations } from '../shard-plan.mjs';
import { assignProjects, parseShard, projectOf, shardTasks } from '../shard.mjs';

const tasks = [];
for (let i = 0; i < 40; i++) for (const t of ['lint', 'typecheck', 'build:ui']) tasks.push(`pkg-${i}:${t}`);

describe('shard', () => {
  it('splits the same way every time', () => {
    for (const weights of [undefined, Object.fromEntries(tasks.map((t) => [projectOf(t), projectOf(t).length]))])
      expect(shardTasks(tasks, 2, 4, { weights })).toEqual(shardTasks([...tasks], 2, 4, { weights }));
  });

  it('gives every task to exactly one shard, and keeps a project together', () => {
    for (const weights of [undefined, Object.fromEntries(tasks.map((t, i) => [projectOf(t), ((i * 7) % 13) + 1]))]) {
      const parts = [1, 2, 3, 4].map((n) => shardTasks(tasks, n, 4, { weights }));
      expect(parts.flat().toSorted()).toEqual([...tasks].toSorted());
      const homes = new Map();
      parts.forEach((part, n) =>
        part.forEach((t) => homes.set(projectOf(t), new Set([...(homes.get(projectOf(t)) ?? []), n]))),
      );
      for (const set of homes.values()) expect(set.size).toBe(1);
    }
  });

  it('balances within the heaviest project when weights exist', () => {
    const weights = Object.fromEntries(Array.from({ length: 30 }, (_, i) => [`pkg-${i}`, 1 + ((i * 37) % 23)]));
    const of = assignProjects(tasks, 4, { weights });
    // projects pkg-30.. have no weight: they count as the mean, so measure with the same rule
    const mean = Object.values(weights).reduce((a, b) => a + b, 0) / 30;
    const total = [0, 0, 0, 0];
    for (const [p, at] of of) total[at - 1] += p in weights ? weights[p] : mean;
    expect(Math.max(...total) - Math.min(...total)).toBeLessThanOrEqual(Math.max(...Object.values(weights)));
  });

  it('falls back to the hash of the name without weights, and honours a pin', () => {
    const a = assignProjects(tasks, 4);
    expect(new Set(a.values()).size).toBeGreaterThan(1);
    expect(assignProjects(tasks, 4, { weights: {} })).toEqual(a);
    expect(assignProjects(tasks, 4, { pinned: { 'pkg-3': 4 } }).get('pkg-3')).toBe(4);
  });

  it('parses N/M', () => {
    expect(parseShard('2/4')).toEqual({ index: 2, count: 4 });
    expect(() => parseShard('5/4')).toThrow();
  });

  describe('readDurations', () => {
    const write = (text) => {
      const file = join(mkdtempSync(join(tmpdir(), 'durations-')), 'd.json');
      writeFileSync(file, text);
      return file;
    };

    it('reads an object of seconds', () => {
      expect(readDurations(write('{"a:lint": 2.5}'))).toEqual({ 'a:lint': 2.5 });
    });

    it('refuses a malformed file', () => {
      expect(() => readDurations(write('{not json'))).toThrow();
      expect(() => readDurations(write('{"a:lint": "slow"}'))).toThrow(/seconds/);
      expect(() => readDurations(write('null'))).toThrow(/seconds/);
    });

    it('refuses an unreadable file', () => {
      expect(() => readDurations(join(tmpdir(), 'durations-missing', 'd.json'))).toThrow(/ENOENT/);
    });
  });
});
