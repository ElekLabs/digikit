import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('solo owner, built from the module C file', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'track-solo-'));
  try {
    const binary = path.join(directory, 'solo');
    const here = import.meta.dirname;
    execFileSync('cc', ['-std=c11', '-Wall', '-Wextra', '-Werror', path.join(here, 'solo-driver.c'), path.join(here, '../src/c/solo.c'), '-o', binary]);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
