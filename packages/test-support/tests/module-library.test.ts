import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import type { HeaderReader } from '@digi/workbench-core/modules/header-reader.ts';
import { libraryModuleOf } from '../src/module-library.ts';

const reader = (name: string | null): HeaderReader => ({
  header: () =>
    name === null
      ? null
      : { name, role: 0, runtime: 0, version: 0, size: 4, abi: 0, group: 'Tools', table: null, tableError: null },
});

const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'module-library-')), 'a.dkm');
fs.writeFileSync(file, 'abcd');

test('a module file becomes a library module with its store path and hash', async () => {
  const module = await libraryModuleOf(reader('test/a'), 'test/a', file);
  assert.equal(module.path, 'modules/tool/test-a.dkm');
  assert.equal(module.file_size, 4);
});

test('a file that is not the named module is refused', async () => {
  await assert.rejects(libraryModuleOf(reader('test/b'), 'test/a', file), /holds module test\/b, not test\/a/);
  await assert.rejects(libraryModuleOf(reader(null), 'test/a', file), /not a module file/);
});
