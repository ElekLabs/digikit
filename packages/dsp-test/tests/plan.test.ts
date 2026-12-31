import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterAll, describe, expect, it } from 'vitest';
import baseline from '../baseline.dsp.ts';
import { testFiles } from '../src/files.ts';
import {
  check,
  chord,
  clean,
  click,
  clipping,
  dc,
  dspTest,
  instructions,
  jump,
  matches,
  note,
  peak,
  planFor,
  plansFor,
  play,
  sine,
  unrepeating,
  smooth,
  sweep,
  tone as toneAt,
  type Declaration,
  type Listed,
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
    const cases = planFor(all, declared, false).cases;
    expect(cases.find((c): c is PlayCase => c.kind === 'play')!.steps.map((step) => step.values)).toEqual([[1, 2]]);
    expect(cases.filter((c): c is MoveCase => c.kind === 'move').map((c) => c.values)).toEqual([undefined, [1, 2]]);
  });

  it('makes two cases from one play without one changing the other', () => {
    const two = dspTest('Two', () => {
      const base = play(sine('220 Hz', 0.5)).for('1 s');
      return [
        base
          .set({ MODE: 1 })
          .expect(peak({ max: 1 }))
          .named('one'),
        base
          .set({ MODE: 2 })
          .expect(peak({ max: 1 }))
          .named('two')
          .expect(peak({ max: 1 })),
      ];
    });
    const made = planFor(two, declared, false).cases as PlayCase[];
    expect(made.map((c) => [c.name, c.steps[0]!.values[1], c.checks.length])).toEqual([
      ['one', 1, 1],
      ['two', 2, 2],
    ]);
  });

  it('keeps the values that are set in the steps after, and each mix in its own step', () => {
    const steps = dspTest('Steps', () => [
      play(sine('220 Hz', 0.5))
        .set({ TONE: 2 })
        .mix(1)
        .for('2 blocks')
        .next()
        .set({ MODE: 3 })
        .for('1 s')
        .expect(peak({ max: 1 }).from('2 blocks')),
    ]);
    const [made] = planFor(steps, declared, false).cases as PlayCase[];
    expect(made!.steps).toEqual([
      { blocks: 2, values: [2], mix: 1 },
      { blocks: 1500, values: [2, 3] },
    ]);
    expect(made!.checks[0]).toEqual({ kind: 'peak', max: 1, blocks: [2, 1502] });
  });

  it('gives each module the baseline and then the tests of its folder', () => {
    const named = (name: string) => dspTest(name, () => []);
    const plans = plansFor([{ ...declared, folder: 'modules/fx/a/b' }, declared], false, named('Baseline'), {
      'modules/fx/a/b/tests/dsp/z.dsp.ts': named('Z'),
      'modules/fx/a/b/tests/dsp/a.dsp.ts': named('A'),
      'modules/fx/a/bb/tests/dsp/c.dsp.ts': named('C'),
    });
    expect(plans.map((p) => [p.name, p.baseline])).toEqual([
      ['Baseline', true],
      ['A', false],
      ['Z', false],
      ['Baseline', true],
    ]);
  });

  it('asks a module that could not be declared for no test of its own, and goes on to the next', () => {
    const own = dspTest('Own', () => [
      play(sine('220 Hz', 0.5))
        .set({ TONE: 1 })
        .for('1 s')
        .expect(peak({ max: 1 })),
    ]);
    const failed = { ...declared, parameters: [], folder: 'modules/fx/a/b', error: 'no build' };
    const plans = plansFor(
      [failed, declared],
      false,
      dspTest('Baseline', () => []),
      {
        'modules/fx/a/b/tests/dsp/a.dsp.ts': own,
      },
    );
    expect(plans.map((p) => [p.name, p.baseline])).toEqual([
      ['Baseline', true],
      ['Baseline', true],
    ]);
  });
});

describe('a wrong test', () => {
  const steady = () => toneAt('1 kHz', { level: 0.5, tolerance: 0.01 }).steady({ level: 1, phase: 1 });
  const tone = (m: Module) => m.parameter('TONE');
  const short = () => play(sine('1 kHz', 0.5)).for('1 s');
  const cases: [string, (module: Module) => unknown, RegExp][] = [
    ['time', () => sweep('min', 'max', '2'), /"2" is not a time/],
    ['note', () => note('H2'), /"H2" is not a note/],
    ['level', () => click().below('-30'), /"-30" is not a level/],
    ['parameter', (m) => m.parameter('NONE'), /test\/all has no parameter "NONE"\. It has TONE, MODE\./],
    [
      'range',
      () =>
        short()
          .set({ TONE: 64 })
          .expect(peak({ max: 1 })),
      /64 is outside Tone: -64 to 63\./,
    ],
    ['set twice', () => play(chord()).set({ TONE: 1 }).set({ tone: 2 }), /tone is set\(\) twice/],
    ['set and moved', (m) => play(chord()).set({ TONE: 1 }).move(tone(m), jump('min', 'max')), /do not set\(\) it/],
    ['length of a move', (m) => play(chord()).for('1 s').move(tone(m), jump('min', 'max')), /Leave for\(\)/],
    ['length twice', () => short().for('2 s'), /for\(\) is given twice/],
    ['step with no length', () => play(chord()).next(), /needs a length before next\(\)/],
    [
      'set and each block',
      () =>
        play(sine('1 kHz', 0.5))
          .set({ TONE: 1 })
          .eachBlock('TONE', [1])
          .expect(peak({ max: 1 })),
      /a value each block/,
    ],
    ['moved input', (m) => play(unrepeating()).move(tone(m), jump('min', 'max')), /does not take a stored input/],
    [
      'fixed chord',
      () =>
        play(chord())
          .for('1 s')
          .expect(peak({ max: 1 })),
      /takes a sine, a note or a stored input/,
    ],
    ['after the end', () => short().expect(peak({ max: 1 }).from('2 s')), /after the end of the play/],
    [
      'short steady',
      () => play(sine('1 kHz', 0.5)).for('799 blocks').expect(steady()),
      /steady\(\) needs a play of at least 800 blocks, not 799\./,
    ],
    ['narrowed steady', () => short().expect(steady().from('1 s')), /steady\(\) is of the whole play/],
    [
      'cost of no block',
      () =>
        play(sine('1 kHz', 0.5))
          .for('1 blocks')
          .expect(instructions({ atMost: 1, of: 'steady' })),
      /instructions\(\) needs a play of at least 2 blocks, not 1\./,
    ],
    [
      'narrowed cost',
      () => short().expect(instructions({ atMost: 1, of: 'idle' }).from('2 blocks')),
      /instructions\(\) is of the whole play/,
    ],
    ['no bound', (m) => check(m).expect(), /at least one bound/],
    ['no check', () => short().expect(), /at least one check/],
    ['moving bound in check', (m) => check(m).expect(...smooth(click().below('-30 dB'))), /click needs a knob/],
    [
      'module bound in move',
      (m) =>
        play(chord())
          .move(tone(m), jump('min', 'max'))
          .expect(...clean(clipping().atMost(0))),
      /clipping is of the whole module/,
    ],
    [
      'two bounds',
      (m) => check(m).expect(...clean(clipping().atMost(0), clipping().atMost(1))),
      /two bounds for clipping/,
    ],
    ['share', () => click().below('-30 dB').orShareUnder('10 %'), /applies to dc/],
    ['reference', () => dc().below('-50 dBFS').noReference('TONE'), /noReference\(\) applies to/],
    ['exception', () => clipping().atMost(0).except('test/all', 'why', 'TONE'), /leave the parameter out/],
  ];

  it.each(cases)('%s fails with a message', (_, wrong, message) => {
    const wrongTest = dspTest('Wrong', ({ module }) => {
      const made = wrong(module) as { toCase?: unknown } | undefined;
      // a value is judged when its case is made
      return typeof made?.toCase === 'function' ? [made as Listed] : [];
    });
    expect(() => planFor(wrongTest, declared, false)).toThrow(message);
  });

  it('refuses a case with no expect()', () => {
    const unfinished = dspTest('Wrong', () => [short() as never]);
    expect(() => planFor(unfinished, declared, false)).toThrow(/A case of Wrong has no expect\(\)/);
  });
});

describe('a play of a machine', () => {
  const built = (channels: 1 | 2) =>
    planFor(
      dspTest('One', () =>
        [
          play(note('C4')).for('2 blocks').expect(matches('ref/x')),
          play(note('C4'))
            .set({ NONE: 1 })
            .for('2 blocks')
            .expect(peak({ max: 1 }))
            .notRunIf(channels === 1, 'No such knob.'),
        ].slice(0, channels === 1 ? 2 : 1),
      ),
      { ...declared, kind: 'machine', voice: { channels, delay: 0 } },
      false,
    ).cases as PlayCase[];

  it('compares a table of each channel that the voice has', () => {
    const files = (channels: 1 | 2) => built(channels)[0]!.checks.map((c) => c.kind === 'matches-table' && c.file);
    expect(files(2)).toEqual(['ref/x-l.f32', 'ref/x-r.f32']);
    expect(files(1)).toEqual(['ref/x-l.f32']);
  });

  it('asks nothing of a case that the device cannot run, also with a knob that it does not have', () => {
    expect(built(1)[1]).toMatchObject({ notRun: 'No such knob.', steps: [], checks: [] });
  });
});

describe('testFiles', () => {
  const root = mkdtempSync(join(tmpdir(), 'dsp-files-'));
  afterAll(() => rmSync(root, { recursive: true, force: true }));

  it('finds the test files of the modules, templates and fixture modules by place and name, and no others', () => {
    const files = [
      'modules/fx/a/b/tests/dsp/b.dsp.ts',
      'modules/fx/a/b/tests/dsp/a.dsp.ts',
      'modules/fx/a/b/tests/dsp/helper.ts',
      'sdk/templates/fx/tests/dsp/c.dsp.ts',
      'tests/fixtures/modules/d/tests/dsp/d.dsp.ts',
      'elsewhere/e/tests/dsp/e.dsp.ts',
    ];
    for (const file of files) {
      mkdirSync(join(root, file, '..'), { recursive: true });
      writeFileSync(join(root, file), '');
    }
    expect(testFiles(root)).toEqual([
      'modules/fx/a/b/tests/dsp/a.dsp.ts',
      'modules/fx/a/b/tests/dsp/b.dsp.ts',
      'sdk/templates/fx/tests/dsp/c.dsp.ts',
      'tests/fixtures/modules/d/tests/dsp/d.dsp.ts',
    ]);
  });
});
