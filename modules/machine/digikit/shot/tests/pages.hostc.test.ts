import { C_SANITIZE_FLAGS } from '@digi/test-support/c-harness';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'vitest';

test('pages draw the region over the viewport, cache failed peak fetches per token and show the zoom', () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), 'shot-pages-'));
  try {
    const binary = path.join(directory, 'pages-host');
    const module = path.join(import.meta.dirname, '..');
    const root = path.join(module, '../../../..');
    execFileSync(
      'cc',
      [
        '-std=c11',
        '-Wall',
        '-Wextra',
        '-Werror',
        ...C_SANITIZE_FLAGS,
        '-I',
        path.join(module, '../../../../sdk/include'),
        '-I',
        path.join(module, 'src'),
        '-I',
        path.join(module, 'tests/stub'),
        path.join(module, 'tests/pages-host.c'),
        path.join(module, 'src/pages.c'),
        path.join(module, 'src/sample_view.c'),
        path.join(module, 'src/shot_play.c'),
        path.join(root, 'sdk/src/sample/loop_piece.c'),
        path.join(module, '../../../../runtime/apps/ui-components/src/sub_canvas.c'),
        // the zoom and scroll, the waveform and its parts and the PLAY mark, which the module links into itself: the test compiles the same C
        ...['viewport', 'fraction', 'frame_window', 'ui/play_mark', 'ui/peaks', 'ui/range_markers', 'ui/playhead', 'ui/waveform'].map((n) =>
          path.join(root, `sdk/src/sample/${n}.c`),
        ),
        '-o',
        binary,
      ],
    );
    execFileSync(binary, { timeout: 120_000 });
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});
