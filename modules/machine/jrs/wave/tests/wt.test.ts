import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('the table builder: levels, GEN from a seed, FRMS, PTCH and SPEC conversions', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'wave-wt-'));
  try {
    const binary = path.join(directory, 'wt-host');
    const module = path.join(import.meta.dirname, '..');
    execFileSync(
      'cc',
      [
        '-std=c11',
        '-Wall',
        '-Wextra',
        '-Werror',
        '-O1',
        '-I',
        path.join(module, 'src'),
        path.join(module, 'tests/wt-host.c'),
        path.join(module, 'src/wt.c'),
        path.join(module, 'src/wt_gen.c'),
        path.join(module, 'src/wt_conv.c'),
        '-lm',
        '-o',
        binary,
      ],
      { timeout: 60_000 },
    );
    execFileSync(binary, { timeout: 60_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}, 120_000);
