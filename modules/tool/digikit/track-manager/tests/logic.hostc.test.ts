import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('track_names codec and grid_cursor, built from the module C files', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'track-manager-'));
  try {
    const binary = path.join(directory, 'logic');
    const here = import.meta.dirname;
    execFileSync(
      'cc',
      [
        '-std=c11',
        '-Wall',
        '-Wextra',
        '-Werror',
        '-I',
        path.join(here, '../../../../../sdk/include'),
        path.join(here, 'logic-driver.c'),
        path.join(here, '../src/c/track_names.c'),
        path.join(here, '../src/c/grid_cursor.c'),
        path.join(here, '../../../../../runtime/apps/ui-components/src/text.c'),
        '-o',
        binary,
      ],
    );
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
