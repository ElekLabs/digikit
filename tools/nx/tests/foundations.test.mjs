// The foundations of the device tests (foundations.mjs, docs/TESTING.md "Foundations"): the files more than the limit of device tests import.
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { checkTargets, foundationFiles } from '../foundations.mjs';

describe('foundationFiles', () => {
  const root = mkdtempSync(join(tmpdir(), 'foundations-'));
  afterAll(() => rmSync(root, { recursive: true, force: true }));
  for (const name of ['a', 'b', 'c']) {
    mkdirSync(join(root, name), { recursive: true });
    writeFileSync(join(root, name, `${name}.device.test.ts`), '');
  }
  writeFileSync(join(root, 'a', 'x.manual.device.test.ts'), '');
  // every test imports shared.ts; only a imports own.ts; a test file is no foundation
  const importInputs = ([test]) => [
    `{workspaceRoot}/${test}`,
    '{workspaceRoot}/packages/p/shared.ts',
    ...(test.startsWith('a/') ? ['{workspaceRoot}/packages/p/own.ts', '{workspaceRoot}/packages/p/data.json'] : []),
  ];

  it('holds the TypeScript files that more than the limit of device test files import, a manual test excluded', () => {
    expect([...foundationFiles(root, importInputs, 2)]).toEqual(['{workspaceRoot}/packages/p/shared.ts']);
    expect([...foundationFiles(root, (files) => importInputs(files), 3)]).toEqual([]);
  });
});

describe('checkTargets', () => {
  it('gives the basic device check the product foundations and the canary the test-code foundations and its group files', () => {
    const got = checkTargets(
      new Set([
        '{workspaceRoot}/packages/dk-session/src/bytes.ts',
        '{workspaceRoot}/packages/test-support/src/clone.ts',
      ]),
    );
    expect(got.device.inputs).toEqual(['{workspaceRoot}/packages/dk-session/src/bytes.ts']);
    expect(got['harness-device-check'].inputs).toContain('{workspaceRoot}/packages/test-support/src/clone.ts');
    expect(got['fx-track-ui-device-check'].inputs).not.toContain('{workspaceRoot}/packages/test-support/src/clone.ts');
  });
});
