import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('pages draw the region, cache failed peak fetches per token and show the zoom', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-pages-'));
  try {
    const binary = path.join(directory, 'pages-host');
    const module = path.join(import.meta.dirname, '..');
    execFileSync(
      'cc',
      [
        '-std=c11',
        '-Wall',
        '-Wextra',
        '-Werror',
        '-I',
        path.join(module, '../../../../sdk/include'),
        '-I',
        path.join(module, 'src'),
        '-I',
        path.join(module, 'tests/stub'),
        path.join(module, 'tests/pages-host.c'),
        path.join(module, 'src/pages.c'),
        path.join(module, 'src/sample_view.c'),
        path.join(module, '../../../../runtime/apps/ui-components/src/sub_canvas.c'),
        // the sample view's drawing and viewport arithmetic are the system package's (dk_sample_view_*): the test compiles the same C
        path.join(module, '../../../../runtime/apps/ui-components/src/sample_view.c'),
        '-o',
        binary,
      ],
    );
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
