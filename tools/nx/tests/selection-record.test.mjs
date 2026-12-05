// The rule that picked each half (selection-record.mjs, the `why` of the selection code) and the minutes by rule (gate-history/selection.mjs),
// over fixture data: no real out/ dirs.
import { describe, expect, it } from 'vitest';
import { ownershipSelection } from '../device-owners.mjs';
import { applyConfinement } from '../selection-files.mjs';
import { narrowToPrimary } from '../primary-device.mjs';
import { halvesOf, ruleOf } from '../selection-record.mjs';
import { ranHalves, skippedHalves } from '../test-subset.mjs';
import { headline, minutesByRule, stampMs } from '../gate-history/selection.mjs';

const proj = (name, root, files, subjects = []) => ({
  name,
  root,
  subjects,
  targets: files.flatMap((f) => ['dt2', 'dn2'].map((d) => `test-device--${f}--${d}`)),
  metadata: { runtimeAcceptance: [{ files: files.map((f) => `tests/${f}.device.test.ts`) }] },
});

describe('the rule of a selected test', () => {
  const projects = [proj('core/input', 'core/input', ['a']), proj('core/ui', 'core/ui', ['b'], ['core/input'])];

  it('names the owner rule and the changed file for a source of the owning project', () => {
    const got = ownershipSelection(projects, { changed: ['core/input/src/x.rs'] });
    const a = got.tests.find((t) => t.project === 'core/input');
    expect(a.why).toEqual([{ rule: 'owner', file: 'core/input/src/x.rs', detail: 'core/input' }]);
    // core/ui names core/input as its subject: the same file selects it by the owner rule too
    expect(got.tests.find((t) => t.project === 'core/ui').why[0].rule).toBe('owner');
  });

  it('separates a firmware declaration, an edit of the test file and an import', () => {
    const got = ownershipSelection(projects, {
      changed: ['ports/fw/input.toml', 'core/ui/tests/b.device.test.ts', 'core/input/tests/helper.ts'],
      portUsers: () => ['core/input'],
      closureOf: (root, file) => (root === 'core/ui' ? [`${root}/${file}`, 'core/input/tests/helper.ts'] : []),
    });
    const rules = (name) => got.tests.find((t) => t.project === name).why.map((w) => `${w.rule} ${w.file}`);
    expect(rules('core/input')).toContain('ports ports/fw/input.toml');
    expect(rules('core/ui')).toContain('record core/ui/tests/b.device.test.ts');
    expect(rules('core/ui')).toContain('imports core/input/tests/helper.ts');
  });

  it('keeps the reasons of a test chosen twice', () => {
    const t = (rule) => ({ project: 'p', file: 'f', targets: [], why: [{ rule, file: 'x' }] });
    const got = applyConfinement({ tests: [t('area'), t('owner')], deviceFiles: [] }, [t('named')], ['x']);
    expect(got.tests).toHaveLength(1);
    expect(got.tests[0].why.map((w) => w.rule)).toEqual(['area', 'owner', 'named']);
  });

  it('puts the strongest rule first', () => {
    expect(ruleOf([{ rule: 'smoke' }, { rule: 'owner' }, { rule: 'rotation' }])).toBe('owner');
  });
});

describe('the halves a selection runs and skips', () => {
  const test = { project: 'p', file: 'a', targets: ['test-device--a--dn2'], why: [{ rule: 'area', file: 'x' }] };
  const full = { ...test, targets: ['test-device--a--dn2', 'test-device--a--dt2'] };
  const picked = (extra = {}) => ({ smoke: [], fixed: [], conformance: [], deviceHalves: [], ...extra });
  const smoke = ['s:test-device--s--dn2'];
  const ran = (pairs) => ranHalves(pairs, smoke);
  const base = { smokeHalves: smoke, mapped: [], deviceFiles: [], skipped: [] };

  it('gives each skipped half the reason of its owner: confined, narrowed to the primary device, or only affected', () => {
    const [narrowed] = narrowToPrimary([full], { primary: 'dn2' });
    const affected = new Set(['p:test-device--a--dt2', 'q:test-device--z--dn2']);
    const chosen = [{ project: 'p', target: 'test-device--a--dn2' }];
    expect(skippedHalves(affected, chosen, smoke, { tests: [narrowed], primary: 'dn2' })).toEqual([
      { id: 'p:test-device--a--dt2', why: 'primary device dn2: other-device half of a selected file' },
      { id: 'q:test-device--z--dn2', why: 'affected by Nx, no changed file selects it' },
    ]);
    expect(skippedHalves(affected, chosen, smoke, { confined: true })[0].why).toBe(
      'only selection files and documentation changed',
    );
  });

  it('attributes a rotated half to rotation', () => {
    const pairs = full.targets.map((target) => ({ project: 'p', target }));
    const got = halvesOf({
      ...base,
      tests: [{ ...full, rotated: ['test-device--a--dt2'] }],
      picked: picked(),
      ran: ran(pairs),
      rotation: { n: 4, slice: 1 },
    });
    expect(got.halves.map((h) => [h.id, h.rule])).toEqual([
      ['p:test-device--a--dn2', 'area'],
      ['p:test-device--a--dt2', 'rotation'],
    ]);
  });

  it('adds the smoke halves with the hub that asked for them and drops halves cut by --limit', () => {
    const smokeWhy = [{ rule: 'smoke', file: 'hub.ts', detail: 'hub' }];
    const got = halvesOf({
      ...base,
      tests: [test],
      picked: picked({ smoke: [{}], smokeWhy }),
      ran: ran([{ project: 'gate-device-smoke', target: 'device' }]),
    });
    expect(got.halves).toEqual([{ id: 's:test-device--s--dn2', rule: 'smoke', why: smokeWhy }]);
  });
});

describe('minutes by rule', () => {
  const row = (key, total, wait = 0) => ({ key, id: key, total, wait, run: total - wait });
  const owned = { scope: 'owned', halves: [{ id: 'p:test-device--a--dn2', rule: 'area' }] };

  it('sums task, wait and run minutes per rule, with older runs unrecorded', () => {
    const out = minutesByRule([
      {
        record: owned,
        rows: [row('p:test-device--a--dn2', 600, 120), row('p:test-device--z--dn2', 60), row('p:lint', 999)],
      },
      { record: null, rows: [row('q:test-device--b--dt2', 300, 100)] },
      { record: { scope: 'all', halves: [] }, rows: [row('q:test-device--c--st', 60)] },
    ]);
    expect(out.map((r) => [r.rule, r.halves, r.taskMin, r.waitMin, r.runMin])).toEqual([
      ['area', 1, 10, 2, 8],
      ['unrecorded', 1, 5, 100 / 60, 200 / 60],
      ['unlisted', 1, 1, 0, 1],
      ['all', 1, 1, 0, 1],
    ]);
  });
});

describe('headline numbers', () => {
  const run = (target, ms, code = 0, id = `p:${target}`) => ({ target, ms, code, id });

  it('counts device halves only for the hit rate and failers, all tasks for the share', () => {
    const executed = [
      run('test-device--a--dn2', 60000),
      run('test-device--a--dn2', 60000, 1),
      run('test-device--a--dn2', 60000, 1),
      run('test-device--dn2', 60000),
      run('test-device', 5000),
      run('lint', 60000),
    ];
    const got = headline(executed, [run('test-device--a--dn2', 1), run('lint', 1)]);
    expect(got).toMatchObject({ hits: 1, executedHalves: 4, hitRate: 0.2 });
    expect(got.deviceMin).toBeCloseTo(4);
    expect(got.share).toBeCloseTo(4 / (4 + 1 + 5 / 60));
    expect(got.failers).toEqual([{ id: 'p:test-device--a--dn2', n: 2 }]);
  });

  it('reads the stamp of a gate run dir', () => {
    expect(stampMs('2026-12-04T17-09-12-683Z-device')).toBe(Date.parse('2026-12-04T17:09:12.683Z'));
  });
});
