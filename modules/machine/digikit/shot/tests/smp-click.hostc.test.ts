import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('the SMP click opens the list on the shown value and sets a pick as a turn', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-smp-click-'));
  try {
    const binary = path.join(directory, 'smp-click-host');
    const module = path.join(import.meta.dirname, '..');
    execFileSync('cc', [
      '-std=c11',
      '-Wall',
      '-Wextra',
      '-Werror',
      // the declaration tables of module.c leave their reserved fields to zero
      '-Wno-missing-field-initializers',
      '-I',
      path.join(module, '../../../../sdk/include'),
      '-I',
      path.join(module, 'src'),
      '-I',
      path.join(module, 'tests/stub'),
      path.join(module, 'tests/smp-click-host.c'),
      '-o',
      binary,
    ]);
    execFileSync(binary, { stdio: 'inherit' });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
