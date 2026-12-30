import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';
import { compileHost } from './host-c.ts';

test('generators, built from the module C files', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'mantra-'));
  try {
    const binary = path.join(directory, 'generators');
    compileHost(binary, 'generators-driver.c', ['generators.c', 'name_hash.c']);
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
