// The cut of the explain walk (explain.mjs, read by `test:fanout`): which tasks Nx reaches
// by a reason that can change what a device sees. Fixture reasons, no Nx run.
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { reachedTasks, readExplain } from '../explain.mjs';

const OBJ = 'runtime/core/build/runtime.dko.json';
const SRC = 'runtime/core/src/a.rs';
const projects = [
  { name: 'core', root: 'runtime/core', config: { 'build-objects': { outputs: [`{workspaceRoot}/${OBJ}`] } } },
  { name: 'mod', root: 'modules/m', config: { pack: { outputs: ['{workspaceRoot}/dist/m.dkm'] } } },
  { name: 'tests', root: 'tests/t', config: { 'test-device--a--d1': {}, 'test-device--b--d1': {} } },
];
const file = (f) => ({ kind: 'input-file', file: f, pattern: f });
const dep = (producer) => ({ kind: 'dependent-output', producer });
const walk = (reasons, extra = {}) =>
  reachedTasks(new Map(Object.entries(reasons)), projects, {
    differs: new Set(),
    ignored: new Set(),
    configChange: () => ({ metadataOnly: false, all: true, records: new Set() }),
    ...extra,
  });

describe('the explain walk cut', () => {
  it('reaches a device run through an object only when the object differs from the base', () => {
    const reasons = { 'core:build-objects': [file(SRC)], 'tests:test-device--a--d1': [dep('core:build-objects')] };
    expect(walk(reasons).has('tests:test-device--a--d1')).toBe(false);
    expect(walk(reasons, { differs: new Set([OBJ]) }).has('tests:test-device--a--d1')).toBe(true);
  });

  it('reaches a device run through a pack only by a live reason of the pack, not by an ignored file', () => {
    const reasons = { 'mod:pack': [file('modules/m/x.c')], 'tests:test-device--a--d1': [dep('mod:pack')] };
    expect(walk(reasons).has('tests:test-device--a--d1')).toBe(true);
    expect(walk(reasons, { ignored: new Set(['modules/m/x.c']) }).has('tests:test-device--a--d1')).toBe(false);
  });

  it('keeps a reason of another kind, such as a lockfile moving the ecosystem, live', () => {
    const reasons = {
      'mod:pack': [{ kind: 'moved-ecosystem', file: 'pnpm-lock.yaml' }],
      'tests:test-device--a--d1': [dep('mod:pack')],
    };
    expect(walk(reasons).has('tests:test-device--a--d1')).toBe(true);
  });

  it('reaches the device run itself by its own changed input', () => {
    expect(walk({ 'tests:test-device--b--d1': [file('tests/t/b.device.test.ts')] }).size).toBe(1);
  });

  it('treats a deleted project.json as no reason, a records-only edit as live for tests and dead for a build', () => {
    const reasons = {
      'mod:pack': [{ kind: 'project-configuration', file: 'modules/m/project.json' }],
      'tests:test-device--a--d1': [{ kind: 'deleted-project-configuration', file: 'tests/t/project.json' }],
      'tests:test-device--b--d1': [{ kind: 'project-configuration', file: 'tests/t/project.json' }],
    };
    const recordsOnly = { configChange: () => ({ metadataOnly: false, all: false, records: new Set(['r']) }) };
    expect([...walk(reasons, recordsOnly)]).toEqual(['tests:test-device--b--d1']);
    const metadata = { configChange: () => ({ metadataOnly: true, all: false, records: new Set() }) };
    expect(walk(reasons, metadata).size).toBe(0);
  });
});

describe('the explain file', () => {
  const dir = mkdtempSync(join(tmpdir(), 'explain-'));
  afterAll(() => rmSync(dir, { recursive: true, force: true }));

  it('reads no file as nothing affected, a malformed one as an error', () => {
    expect(readExplain(join(dir, 'none.json'))).toEqual({});
    const bad = join(dir, 'bad.json');
    writeFileSync(bad, '{"affected": ');
    expect(() => readExplain(bad)).toThrow(/cannot read the explain file/);
  });

  it('keeps a changed input of a device run that also feeds only unchanged objects, and ignores it for a producer', () => {
    const reasons = {
      'core:build-objects': [file('tests/t/fixture.bin')],
      'tests:test-device--a--d1': [file('tests/t/fixture.bin')],
    };
    const ignored = { ignored: new Set(['tests/t/fixture.bin']) };
    expect([...walk(reasons, ignored)]).toEqual(['tests:test-device--a--d1']);
  });
});
