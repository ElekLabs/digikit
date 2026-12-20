import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, test } from 'vitest';

let directory: string;
let binary: string;
beforeAll(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'sample-pool-lifecycle-'));
  binary = path.join(directory, 'lifecycle');
  const module = path.join(import.meta.dirname, '..');
  execFileSync(
    'cc',
    [
      '-std=c11',
      '-Wall',
      '-Wextra',
      '-Werror',
      // Firmware-only geometry uses 32-bit addresses; these paths are not called.
      '-Wno-int-to-pointer-cast',
      '-Wno-pointer-to-int-cast',
      '-I',
      path.join(module, 'src'),
      '-I',
      path.join(module, '../../core/include'),
      '-I',
      path.join(module, '../../../ports/bindings/include'),
      path.join(module, 'tests/pool-lifecycle-host.c'),
      '-o',
      binary,
    ],
    { timeout: 25_000 },
  );
});
afterAll(() => {
  if (directory) fs.rmSync(directory, { recursive: true, force: true });
});
test.each([
  'native-geometry',
  'release-retry',
  'cancel-queued',
  'read-failure',
  'clear-pending',
  'coordinated-clear',
  'external-loss',
  'lifecycle-registration',
  'clear-without-client',
])('DT2 sample pool lifecycle: %s', (scenario) => execFileSync(binary, [scenario], { timeout: 10_000 }));
