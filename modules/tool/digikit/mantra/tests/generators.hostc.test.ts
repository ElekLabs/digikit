import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('generators, built from the module C files', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-'));
  try {
    const binary = path.join(directory, 'generators');
    const here = import.meta.dirname;
    const source = (name: string) => path.join(here, '../src/c/generators', name);
    execFileSync('cc', ['-std=c11', '-Wall', '-Wextra', '-Werror', path.join(here, 'generators-driver.c'), source('generators.c'), source('spiral.c'), source('gravity.c'), '-o', binary]);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
