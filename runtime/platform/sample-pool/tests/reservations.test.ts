import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, test } from 'vitest';

let directory: string;
let binary: string;
beforeAll(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'sample-reservations-'));
  binary = path.join(directory, 'reservations');
  const module = path.join(import.meta.dirname, '..');
  execFileSync(
    'cc',
    [
      '-std=c11',
      '-Wall',
      '-Wextra',
      '-Werror',
      '-I',
      path.join(module, 'src'),
      '-I',
      path.join(module, '../../core/include'),
      path.join(module, 'tests/reservations-host.c'),
      '-o',
      binary,
    ],
    { timeout: 25_000 },
  );
});
afterAll(() => {
  if (directory) fs.rmSync(directory, { recursive: true, force: true });
});
test.each(['queued', 'occupied', 'stale', 'backing', 'clear', 'exhaustion', 'invalid'])(
  'shared sample reservations: %s',
  (scenario) => execFileSync(binary, [scenario], { timeout: 10_000 }),
);
