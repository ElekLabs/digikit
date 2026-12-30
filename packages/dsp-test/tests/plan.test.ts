import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, describe, expect, it } from 'vitest';
import baseline from '../baseline.dsp.ts';
import { testFiles } from '../src/files.ts';
import {
  chord,
  click,
  dspTest,
  note,
  planFor,
  play,
  sweep,
  type Declaration,
  type Module,
  type MoveCase,
  type PlayCase,
} from '../src/index.ts';
import all, { declared } from './all.ts';

const fixture = fileURLToPath(new URL('../../../tests/fixtures/dsp-plan/all.plan.json', import.meta.url));

const movesOf = (one: Declaration, quick: boolean) =>
  planFor(baseline, one, quick).cases.filter((c): c is MoveCase => c.kind === 'move');

const seconds = (move: MoveCase) =>
  move.course.reduce(
    (total, s) =>
      total +
      (s.kind === 'jump' ? s.settle : s.kind === 'sweep' || s.kind === 'wiggle' ? s.seconds + s.settle : s.seconds),
    0,
  );

describe('planFor', () => {
  // Rust reads the same file (packages/dsp-quality/src/plan/tests.rs)
  it('makes the plan that the runner reads', () => {
    expect([planFor(all, declared, false)]).toEqual(JSON.parse(readFileSync(fixture, 'utf8')));
  });

  it('moves every parameter: a continuous one through its course, a stepped one by jumps', () => {
    const [tone, mode] = movesOf(declared, false);
    expect([tone!.parameter, mode!.parameter]).toEqual(['Tone', 'MODE']);
    expect(tone!.course.map((s) => s.kind)).toContain('wiggle');
    expect(mode!.course.filter((s) => s.kind !== 'hold' && s.kind !== 'rest').map((s) => s.kind)).toEqual([
      'jump',
      'jump',
    ]);
    expect([seconds(tone!), seconds(mode!)]).toEqual([7.5, 2.25]);
  });

  it('plays fewer sounds and leaves the wiggle out of a quick run', () => {
    const [tone] = movesOf(declared, true);
    expect(tone!.play).toEqual([{ kind: 'chord' }]);
    expect(tone!.course.map((s) => s.kind)).not.toContain('wiggle');
    // it still ends with a rest in the middle
    expect(tone!.course.slice(-2)).toEqual([
      { kind: 'hold', at: 0.5, seconds: 0.25 },
      { kind: 'rest', seconds: 0.438 },
    ]);
    expect(seconds(tone!)).toBe(5.75);
  });

  it('fills the parameters before a set one with their defaults', () => {
    const fixed = planFor(all, declared, false).cases.find((c): c is PlayCase => c.kind === 'play');
    expect(fixed!.values).toEqual([1, 2]);
  });
});

describe('a wrong value', () => {
  const cases: [string, (module: Module) => void, RegExp][] = [
    ['time', () => sweep('min', 'max', '2'), /"2" is not a time/],
    ['note', () => note('H2'), /"H2" is not a note/],
    ['level', () => click().below('-30'), /"-30" is not a level/],
    ['parameter', (m) => m.parameter('NONE'), /test\/all has no parameter "NONE"\. It has TONE, MODE\./],
    ['range', (m) => play(chord()).set(m.parameter('TONE'), 64), /64 is outside Tone: -64 to 63\./],
  ];

  it.each(cases)('%s fails with a message', (_, wrong, message) => {
    const wrongTest = dspTest('Wrong', ({ module }) => {
      wrong(module);
      return [];
    });
    expect(() => planFor(wrongTest, declared, false)).toThrow(message);
  });
});

describe('testFiles', () => {
  const root = mkdtempSync(join(tmpdir(), 'dsp-files-'));
  afterAll(() => rmSync(root, { recursive: true, force: true }));

  it('finds the test files of a module of this repository by place and name, and of no other folder', () => {
    const own = join(root, 'modules/fx/a/b');
    const folder = join(own, 'tests/dsp');
    mkdirSync(folder, { recursive: true });
    for (const name of ['b.dsp.ts', 'a.dsp.ts', 'helper.ts']) writeFileSync(join(folder, name), '');
    expect(testFiles(root, own)).toEqual([join(folder, 'a.dsp.ts'), join(folder, 'b.dsp.ts')]);
    expect(testFiles(join(root, 'elsewhere'), own)).toEqual([]);
    expect(testFiles(root, join(root, 'modules/fx/a/none'))).toEqual([]);
  });
});
