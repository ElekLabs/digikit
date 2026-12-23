// Where the needs of a device test come from: its own block (`readNeeds`), the old project.json record, and what happens when both exist.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { hasNeeds, needsEditSelectsNothing, readNeeds, withoutNeeds } from '../device-needs.mjs';
import { deviceTestsUnder, records, recordsOfNeeds } from '../device-records.mjs';

const block = (body) =>
  `import { deviceNeeds } from '@digi/test-support/device-needs';\nexport const needs = deviceNeeds(${body});\n`;

describe('readNeeds', () => {
  it('reads the literal block', () => {
    const text = block(
      `{ firmware: 'boot', modules: ['a/b'], aliases: { x: 'y/z' }, plusdrive: true, incidental: [{ module: 'a/b', reason: 'host' }] } as const`,
    );
    expect(readNeeds('a.ts', text)).toEqual({
      firmware: 'boot',
      modules: ['a/b'],
      aliases: { x: 'y/z' },
      plusdrive: true,
      incidental: [{ module: 'a/b', reason: 'host' }],
    });
  });
  it('refuses what is no literal, an unknown field, a missing or a second block', () => {
    expect(() => readNeeds('a.ts', block(`{ modules: [name] }`))).toThrow(/must be a literal/);
    expect(() => readNeeds('a.ts', block(`{ nope: true }`))).toThrow(/unknown field nope/);
    expect(() => readNeeds('a.ts', 'const x = 1;')).toThrow(/a\.ts: the needs block is missing/);
    expect(() => readNeeds('a.ts', block('{}') + block('{}'))).toThrow(/two deviceNeeds blocks/);
  });
  it('withoutNeeds leaves what the test itself says', () => {
    const text = `import a from 'a';\n${block(`{ devices: ['dt2'] }`)}\ndescribeOn('dn2', () => {});\n`;
    expect(withoutNeeds('a.ts', text)).not.toMatch(/dt2|deviceNeeds\(/);
    expect(withoutNeeds('a.ts', text)).toMatch(/describeOn\('dn2'/);
  });
  it('hasNeeds sees the exported block only', () => {
    expect(hasNeeds('a.ts', block('{}'))).toBe(true);
    expect(hasNeeds('a.ts', 'const needs = 1;')).toBe(false);
    expect(hasNeeds('a.ts', '// export const needs = deviceNeeds({})\n')).toBe(false);
  });
});

describe('records', () => {
  const dirs = [];
  const project = (files, json) => {
    const root = mkdtempSync(join(tmpdir(), 'records-'));
    dirs.push(root);
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(join(root, name, '..'), { recursive: true });
      writeFileSync(join(root, name), text);
    }
    if (json) writeFileSync(join(root, 'project.json'), JSON.stringify(json));
    return root;
  };
  afterEach(() => dirs.splice(0).forEach((d) => rmSync(d, { recursive: true, force: true })));

  it('finds the device tests of the project, not the manual ones or those of a nested project', () => {
    const root = project({
      'tests/a.device.test.ts': '',
      'tests/b.manual.device.test.ts': '',
      'tests/nested/project.json': '{}',
      'tests/nested/c.device.test.ts': '',
    });
    expect(deviceTestsUnder(root)).toEqual(['tests/a.device.test.ts']);
  });
  it('makes one record per test from its block and keeps the project records for the other tests', () => {
    const root = project(
      { 'tests/a.device.test.ts': block(`{ dsp: 'sharc', modules: ['m/a'] }`), 'tests/b.device.test.ts': '' },
      { metadata: { runtimeAcceptance: [{ files: ['tests/b.device.test.ts'], modules: ['m/b'] }] } },
    );
    expect(records(root)).toEqual([
      { files: ['tests/b.device.test.ts'], modules: ['m/b'] },
      { files: ['tests/a.device.test.ts'], dsp: 'sharc', modules: ['m/a'] },
    ]);
  });
  it('fails, naming the test, when the block and a project record both declare it', () => {
    const root = project(
      { 'tests/a.device.test.ts': block('{}') },
      { metadata: { runtimeAcceptance: [{ files: ['tests/a.device.test.ts'] }] } },
    );
    expect(() => records(root)).toThrow(
      /tests\/a\.device\.test\.ts: needs are declared in the file and in the runtimeAcceptance record/,
    );
  });
});

describe('needsEditSelectsNothing', () => {
  const file = (body, rest = 'test(1);') => `${block(body)}${rest}\n`;
  const v1 = file(`{ firmware: 'a', modules: ['m/a'], incidental: [{ module: 'm/a', reason: 'x' }] }`);
  it('holds for an edit of the descriptive fields only', () => {
    const v2 = file(`{ firmware: 'b', modules: ['m/a'], incidental: [{ module: 'm/a', reason: 'y' }] }`);
    expect(needsEditSelectsNothing('a.ts', v1, v2)).toBe(true);
  });
  it('does not hold for a change of what loads or of the rest of the file', () => {
    expect(
      needsEditSelectsNothing(
        'a.ts',
        v1,
        file(`{ firmware: 'a', modules: ['m/b'], incidental: [{ module: 'm/a', reason: 'x' }] }`),
      ),
    ).toBe(false);
    expect(
      needsEditSelectsNothing(
        'a.ts',
        v1,
        file(`{ firmware: 'a', dsp: 'sharc', modules: ['m/a'], incidental: [{ module: 'm/a', reason: 'x' }] }`),
      ),
    ).toBe(false);
    expect(needsEditSelectsNothing('a.ts', v1, v1.replace('test(1)', 'test(2)'))).toBe(false);
  });
  it('does not hold for a new or deleted file or one without a block', () => {
    expect(needsEditSelectsNothing('a.ts', null, v1)).toBe(false);
    expect(needsEditSelectsNothing('a.ts', v1, 'x;')).toBe(false);
  });
});

describe('recordsOfNeeds', () => {
  it('gives one record per variant, the shared needs folded in', () => {
    const needs = {
      modules: ['m/a'],
      variants: [{ devices: ['dn2'] }, { devices: ['dt2'], modules: ['m/b'] }],
    };
    expect(recordsOfNeeds('t.ts', needs)).toEqual([
      { files: ['t.ts'], modules: ['m/a'], devices: ['dn2'] },
      { files: ['t.ts'], modules: ['m/a', 'm/b'], devices: ['dt2'] },
    ]);
  });
});
