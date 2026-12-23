import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, test } from 'vitest';

let directory = '';
let binary = '';

beforeAll(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'remote-pacing-'));
  binary = path.join(directory, 'remote-pacing');
  execFileSync('cc', [
    '-std=c11',
    '-Wall',
    '-Wextra',
    '-Werror',
    '-I',
    path.join(import.meta.dirname, '../../../../../sdk/include'),
    path.join(import.meta.dirname, 'remote-pacing.c'),
    path.join(import.meta.dirname, '../../../../../runtime/apps/ui-components/src/text.c'),
    '-o',
    binary,
  ]);
});

afterAll(() => fs.rmSync(directory, { recursive: true, force: true }));

test('remote pacing unit uses the C handler with a controlled block clock', () => {
  execFileSync(binary, { timeout: 120_000 });
});

test('remote commands answer STATE, KEY and RELEASE, refuse malformed bodies and pass on core/input errors', () => {
  execFileSync(binary, ['commands'], { timeout: 120_000 });
});
